// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded cache for immutable, parser-owned face objects.
//!
//! Parsing always happens outside the cache lock. The key includes the catalog
//! generation so a refreshed font inventory cannot reuse stale parser state.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use crate::{
    catalog::FontCatalog,
    error::{FontServiceError, FontServiceResult},
    face::{CatalogGeneration, FontFaceHandle, FontFaceId},
};

/// Backend adapter that turns immutable font bytes into an immutable parsed
/// object. Concrete parser types never cross the font-service API boundary.
pub trait FontFaceParser: Send + Sync {
    type Parsed: Send + Sync + 'static;

    fn parse(&self, face: &FontFaceHandle) -> FontServiceResult<Self::Parsed>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct FaceCacheKey {
    generation: CatalogGeneration,
    face_id: FontFaceId,
}

/// Bounded, thread-safe cache of parsed face objects.
///
/// A cache instance belongs to one font-service backend adapter. It stores no
/// renderer pixel data, shaped runs, mutable native faces or file handles.
pub struct ParsedFaceCache<P: FontFaceParser> {
    parser: P,
    max_entries: usize,
    entries: Mutex<BTreeMap<FaceCacheKey, Arc<P::Parsed>>>,
}

impl<P: FontFaceParser> ParsedFaceCache<P> {
    /// Creates a cache with an explicit entry ceiling.
    pub fn new(parser: P, max_entries: usize) -> FontServiceResult<Self> {
        if max_entries == 0 {
            return Err(FontServiceError::ResourceLimit);
        }

        Ok(Self {
            parser,
            max_entries,
            entries: Mutex::new(BTreeMap::new()),
        })
    }

    /// Returns an existing parsed face or parses it and publishes the
    /// immutable result. Face identity and generation come from one catalog
    /// snapshot, preventing callers from mixing identities across generations.
    ///
    /// Parsing is performed without a lock. Concurrent misses may parse the
    /// same face more than once; only one immutable result is published.
    pub fn get_or_parse(
        &self,
        catalog: &FontCatalog,
        face_id: FontFaceId,
    ) -> FontServiceResult<Arc<P::Parsed>> {
        let face = catalog.face(face_id).ok_or(FontServiceError::FaceUnavailable)?;
        let key = FaceCacheKey {
            generation: catalog.generation(),
            face_id,
        };

        if let Some(parsed) = self
            .entries
            .lock()
            .map_err(|_| FontServiceError::CacheUnavailable)?
            .get(&key)
            .cloned()
        {
            return Ok(parsed);
        }

        let parsed = Arc::new(self.parser.parse(&face)?);
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| FontServiceError::CacheUnavailable)?;

        if let Some(existing) = entries.get(&key) {
            return Ok(existing.clone());
        }

        if entries.len() >= self.max_entries {
            return Err(FontServiceError::ResourceLimit);
        }

        entries.insert(key, parsed.clone());
        Ok(parsed)
    }

    /// Drops entries from older catalog generations after a new catalog has
    /// been published. Existing Arc handles remain valid for active users.
    pub fn retain_generation(
        &self,
        generation: CatalogGeneration,
    ) -> FontServiceResult<usize> {
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| FontServiceError::CacheUnavailable)?;
        let before = entries.len();
        entries.retain(|key, _| key.generation == generation);
        Ok(before - entries.len())
    }

    pub fn len(&self) -> FontServiceResult<usize> {
        self.entries
            .lock()
            .map(|entries| entries.len())
            .map_err(|_| FontServiceError::CacheUnavailable)
    }

    pub fn is_empty(&self) -> FontServiceResult<bool> {
        self.entries
            .lock()
            .map(|entries| entries.is_empty())
            .map_err(|_| FontServiceError::CacheUnavailable)
    }

    pub fn max_entries(&self) -> usize {
        self.max_entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        face::{FontFaceInfo, FontFaceStyle, FontWeight},
        FontCatalogBuilder,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingParser {
        calls: Arc<AtomicUsize>,
    }

    impl FontFaceParser for CountingParser {
        type Parsed = usize;

        fn parse(&self, _face: &FontFaceHandle) -> FontServiceResult<Self::Parsed> {
            Ok(self.calls.fetch_add(1, Ordering::SeqCst) + 1)
        }
    }

    fn catalog(id: u64, generation: u64) -> FontCatalog {
        let mut builder = FontCatalogBuilder::new(CatalogGeneration(generation));
        builder
            .add_face(
                FontFaceInfo {
                    id: FontFaceId(id),
                    family: "Aurea Test".to_owned(),
                    style_name: "Regular".to_owned(),
                    style: FontFaceStyle::Normal,
                    weight: FontWeight(400),
                    source_id: format!("test-{id}"),
                    face_index: 0,
                },
                Arc::<[u8]>::from([1_u8, 2, 3]),
                true,
            )
            .expect("test face should be valid");
        builder.build().expect("test catalog should be valid")
    }

    #[test]
    fn parsed_face_is_reused_within_one_generation() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cache = ParsedFaceCache::new(
            CountingParser { calls: calls.clone() },
            4,
        )
        .expect("cache capacity should be valid");
        let catalog = catalog(1, 1);

        let first = cache
            .get_or_parse(&catalog, FontFaceId(1))
            .expect("first parse should succeed");
        let second = cache
            .get_or_parse(&catalog, FontFaceId(1))
            .expect("cached lookup should succeed");

        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(cache.len().expect("cache lock should be healthy"), 1);
    }

    #[test]
    fn new_generation_does_not_reuse_stale_parsed_face() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cache = ParsedFaceCache::new(
            CountingParser { calls: calls.clone() },
            4,
        )
        .expect("cache capacity should be valid");

        let first = cache
            .get_or_parse(&catalog(1, 1), FontFaceId(1))
            .expect("first generation should parse");
        let second = cache
            .get_or_parse(&catalog(1, 2), FontFaceId(1))
            .expect("second generation should parse");

        assert!(!Arc::ptr_eq(&first, &second));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn cache_enforces_entry_budget() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cache = ParsedFaceCache::new(
            CountingParser { calls },
            1,
        )
        .expect("cache capacity should be valid");

        cache
            .get_or_parse(&catalog(1, 1), FontFaceId(1))
            .expect("first face should fit");

        assert!(matches!(
            cache.get_or_parse(&catalog(2, 1), FontFaceId(2)),
            Err(FontServiceError::ResourceLimit)
        ));
        assert_eq!(cache.len().expect("cache lock should be healthy"), 1);
    }

    #[test]
    fn missing_face_is_reported_without_parsing() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cache = ParsedFaceCache::new(
            CountingParser { calls: calls.clone() },
            4,
        )
        .expect("cache capacity should be valid");

        assert!(matches!(
            cache.get_or_parse(&catalog(1, 1), FontFaceId(2)),
            Err(FontServiceError::FaceUnavailable)
        ));
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn retaining_generation_keeps_active_arcs_valid() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cache = ParsedFaceCache::new(
            CountingParser { calls },
            4,
        )
        .expect("cache capacity should be valid");
        let active = cache
            .get_or_parse(&catalog(1, 1), FontFaceId(1))
            .expect("face should parse");

        assert_eq!(
            cache
                .retain_generation(CatalogGeneration(2))
                .expect("cache lock should be healthy"),
            1
        );
        assert_eq!(cache.len().expect("cache lock should be healthy"), 0);
        assert_eq!(*active, 1);
    }

    #[test]
    fn zero_capacity_is_rejected() {
        let calls = Arc::new(AtomicUsize::new(0));
        assert!(matches!(
            ParsedFaceCache::new(CountingParser { calls }, 0),
            Err(FontServiceError::ResourceLimit)
        ));
    }
}
