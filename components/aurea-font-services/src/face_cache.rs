// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded cache for immutable, parser-owned face objects.
//!
//! Parsing always happens outside the cache lock. Cache identity includes the
//! catalog generation and face ID so refreshed inventories cannot reuse stale
//! parser state.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use crate::{
    catalog::FontCatalog,
    error::{FontServiceError, FontServiceResult},
    face::{CatalogGeneration, FontFaceHandle, FontFaceId},
    fallback::{CoverageStatus, FontCoverageProvider, ParsedFontFace},
};

/// Backend adapter that turns immutable font bytes into an immutable parsed
/// object. Concrete parser types never cross the font-service API boundary.
pub trait FontFaceParser: Send + Sync {
    type Parsed: Send + Sync + 'static;

    fn parse(&self, face: &FontFaceHandle) -> FontServiceResult<Self::Parsed>;

    /// Returns a conservative estimate of all memory retained by this parsed
    /// object, including heap allocations owned by the backend object.
    fn retained_bytes(&self, parsed: &Self::Parsed) -> usize;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct FaceCacheKey {
    generation: CatalogGeneration,
    face_id: FontFaceId,
}

struct CachedFace<T> {
    parsed: Arc<T>,
    retained_bytes: usize,
}

struct CacheState<T> {
    entries: BTreeMap<FaceCacheKey, CachedFace<T>>,
    retained_bytes: usize,
}

impl<T> Default for CacheState<T> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            retained_bytes: 0,
        }
    }
}

/// Bounded, thread-safe cache of parsed face objects.
///
/// A cache instance belongs to one font-service backend adapter. It stores no
/// renderer pixel data, shaped runs, mutable native faces or file handles.
/// Both entry count and retained parser memory are explicitly bounded.
pub struct ParsedFaceCache<P: FontFaceParser> {
    parser: P,
    max_entries: usize,
    max_bytes: usize,
    state: Mutex<CacheState<P::Parsed>>,
}

impl<P: FontFaceParser> ParsedFaceCache<P> {
    /// Creates a cache with explicit entry and retained-memory ceilings.
    pub fn new(parser: P, max_entries: usize, max_bytes: usize) -> FontServiceResult<Self> {
        if max_entries == 0 || max_bytes == 0 {
            return Err(FontServiceError::ResourceLimit);
        }

        Ok(Self {
            parser,
            max_entries,
            max_bytes,
            state: Mutex::new(CacheState::default()),
        })
    }

    /// Returns an existing parsed face or parses it and publishes the
    /// immutable result. Face identity and generation come from one catalog
    /// snapshot, preventing callers from mixing identities across generations.
    ///
    /// Parsing and memory estimation happen without a lock. Concurrent misses
    /// may parse the same face more than once; only one result is published.
    pub fn get_or_parse(
        &self,
        catalog: &FontCatalog,
        face_id: FontFaceId,
    ) -> FontServiceResult<Arc<P::Parsed>> {
        let face = catalog
            .face(face_id)
            .ok_or(FontServiceError::FaceUnavailable)?;
        let key = FaceCacheKey {
            generation: catalog.generation(),
            face_id,
        };

        if let Some(parsed) = self
            .state
            .lock()
            .map_err(|_| FontServiceError::CacheUnavailable)?
            .entries
            .get(&key)
            .map(|entry| entry.parsed.clone())
        {
            return Ok(parsed);
        }

        let parsed = Arc::new(self.parser.parse(&face)?);
        let retained_bytes = self.parser.retained_bytes(&parsed);
        let mut state = self
            .state
            .lock()
            .map_err(|_| FontServiceError::CacheUnavailable)?;

        if let Some(existing) = state.entries.get(&key) {
            return Ok(existing.parsed.clone());
        }

        if state.entries.len() >= self.max_entries {
            return Err(FontServiceError::ResourceLimit);
        }

        let next_bytes = state
            .retained_bytes
            .checked_add(retained_bytes)
            .ok_or(FontServiceError::ResourceLimit)?;
        if next_bytes > self.max_bytes {
            return Err(FontServiceError::ResourceLimit);
        }

        state.entries.insert(
            key,
            CachedFace {
                parsed: parsed.clone(),
                retained_bytes,
            },
        );
        state.retained_bytes = next_bytes;
        Ok(parsed)
    }

    /// Drops entries from older catalog generations after a new catalog has
    /// been published. Existing Arc handles remain valid for active users.
    pub fn retain_generation(&self, generation: CatalogGeneration) -> FontServiceResult<usize> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| FontServiceError::CacheUnavailable)?;
        let before = state.entries.len();
        state.entries.retain(|key, _| key.generation == generation);
        state.retained_bytes = state
            .entries
            .values()
            .map(|entry| entry.retained_bytes)
            .sum();
        Ok(before - state.entries.len())
    }

    pub fn len(&self) -> FontServiceResult<usize> {
        self.state
            .lock()
            .map(|state| state.entries.len())
            .map_err(|_| FontServiceError::CacheUnavailable)
    }

    pub fn is_empty(&self) -> FontServiceResult<bool> {
        self.state
            .lock()
            .map(|state| state.entries.is_empty())
            .map_err(|_| FontServiceError::CacheUnavailable)
    }

    pub fn retained_bytes(&self) -> FontServiceResult<usize> {
        self.state
            .lock()
            .map(|state| state.retained_bytes)
            .map_err(|_| FontServiceError::CacheUnavailable)
    }

    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    pub fn max_bytes(&self) -> usize {
        self.max_bytes
    }
}

/// Coverage adapter that resolves parsed faces through the generation-keyed cache.
/// Repeated fallback queries therefore reuse one immutable parsed object.
pub struct CachedFontCoverage<P: FontFaceParser> {
    cache: ParsedFaceCache<P>,
}

impl<P: FontFaceParser> CachedFontCoverage<P> {
    pub fn new(parser: P, max_entries: usize, max_bytes: usize) -> FontServiceResult<Self> {
        Ok(Self {
            cache: ParsedFaceCache::new(parser, max_entries, max_bytes)?,
        })
    }

    pub fn retain_generation(&self, generation: CatalogGeneration) -> FontServiceResult<usize> {
        self.cache.retain_generation(generation)
    }

    pub fn cached_faces(&self) -> FontServiceResult<usize> {
        self.cache.len()
    }

    pub fn retained_bytes(&self) -> FontServiceResult<usize> {
        self.cache.retained_bytes()
    }
}

impl<P> FontCoverageProvider for CachedFontCoverage<P>
where
    P: FontFaceParser,
    P::Parsed: ParsedFontFace,
{
    fn coverage(
        &self,
        catalog: &FontCatalog,
        face_id: FontFaceId,
        grapheme: &str,
    ) -> FontServiceResult<CoverageStatus> {
        let parsed = self.cache.get_or_parse(catalog, face_id)?;
        parsed.shape_cluster_coverage(grapheme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        FontCatalogBuilder,
        face::{FontFaceInfo, FontFaceStyle, FontWeight},
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingParser {
        calls: Arc<AtomicUsize>,
        retained_bytes: usize,
    }

    impl FontFaceParser for CountingParser {
        type Parsed = usize;

        fn parse(&self, _face: &FontFaceHandle) -> FontServiceResult<Self::Parsed> {
            Ok(self.calls.fetch_add(1, Ordering::SeqCst) + 1)
        }

        fn retained_bytes(&self, _parsed: &Self::Parsed) -> usize {
            self.retained_bytes
        }
    }

    fn parser(calls: Arc<AtomicUsize>, retained_bytes: usize) -> CountingParser {
        CountingParser {
            calls,
            retained_bytes,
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
        let cache = ParsedFaceCache::new(parser(calls.clone(), 16), 4, 64)
            .expect("cache limits should be valid");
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
        assert_eq!(
            cache
                .retained_bytes()
                .expect("cache lock should be healthy"),
            16
        );
    }

    #[test]
    fn new_generation_does_not_reuse_stale_parsed_face() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cache = ParsedFaceCache::new(parser(calls.clone(), 16), 4, 64)
            .expect("cache limits should be valid");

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
        let cache =
            ParsedFaceCache::new(parser(calls, 16), 1, 64).expect("cache limits should be valid");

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
    fn cache_enforces_retained_memory_budget() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cache = ParsedFaceCache::new(parser(calls.clone(), 48), 4, 32)
            .expect("cache limits should be valid");

        assert!(matches!(
            cache.get_or_parse(&catalog(1, 1), FontFaceId(1)),
            Err(FontServiceError::ResourceLimit)
        ));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(cache.len().expect("cache lock should be healthy"), 0);
        assert_eq!(
            cache
                .retained_bytes()
                .expect("cache lock should be healthy"),
            0
        );
    }

    #[test]
    fn missing_face_is_reported_without_parsing() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cache = ParsedFaceCache::new(parser(calls.clone(), 16), 4, 64)
            .expect("cache limits should be valid");

        assert!(matches!(
            cache.get_or_parse(&catalog(1, 1), FontFaceId(2)),
            Err(FontServiceError::FaceUnavailable)
        ));
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn retaining_generation_keeps_active_arcs_valid_and_releases_budget() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cache =
            ParsedFaceCache::new(parser(calls, 16), 4, 64).expect("cache limits should be valid");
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
        assert_eq!(
            cache
                .retained_bytes()
                .expect("cache lock should be healthy"),
            0
        );
        assert_eq!(*active, 1);
    }

    struct ParsedCoverageFace;

    impl ParsedFontFace for ParsedCoverageFace {
        fn shape_cluster_coverage(&self, grapheme: &str) -> FontServiceResult<CoverageStatus> {
            Ok(match grapheme {
                "👩‍💻" => CoverageStatus::Covered,
                "A" => CoverageStatus::Unverified,
                _ => CoverageStatus::Missing,
            })
        }
    }

    struct CoverageCountingParser(Arc<AtomicUsize>);

    impl FontFaceParser for CoverageCountingParser {
        type Parsed = ParsedCoverageFace;

        fn parse(&self, _face: &FontFaceHandle) -> FontServiceResult<Self::Parsed> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(ParsedCoverageFace)
        }

        fn retained_bytes(&self, _parsed: &Self::Parsed) -> usize {
            8
        }
    }

    #[test]
    fn cached_coverage_reuses_parsed_face_and_preserves_complete_grapheme() {
        let calls = Arc::new(AtomicUsize::new(0));
        let coverage = CachedFontCoverage::new(CoverageCountingParser(calls.clone()), 4, 64)
            .expect("cache limits should be valid");
        let catalog = catalog(1, 42);

        let first = coverage
            .coverage(&catalog, FontFaceId(1), "👩‍💻")
            .expect("first coverage check should succeed");
        let second = coverage
            .coverage(&catalog, FontFaceId(1), "👩‍💻")
            .expect("cached coverage check should succeed");

        assert_eq!(first, CoverageStatus::Covered);
        assert_eq!(second, CoverageStatus::Covered);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            coverage
                .cached_faces()
                .expect("cache lock should be healthy"),
            1
        );
        assert_eq!(
            coverage
                .retained_bytes()
                .expect("cache lock should be healthy"),
            8
        );
    }

    #[test]
    fn cached_coverage_preserves_unverified_backend_result() {
        let calls = Arc::new(AtomicUsize::new(0));
        let coverage = CachedFontCoverage::new(CoverageCountingParser(calls), 4, 64)
            .expect("cache limits should be valid");
        let catalog = catalog(1, 43);

        let result = coverage
            .coverage(&catalog, FontFaceId(1), "A")
            .expect("coverage query should succeed");

        assert_eq!(result, CoverageStatus::Unverified);
    }

    struct FailingCoverageFace;

    impl ParsedFontFace for FailingCoverageFace {
        fn shape_cluster_coverage(&self, _grapheme: &str) -> FontServiceResult<CoverageStatus> {
            Err(FontServiceError::MissingGlyphCoverage)
        }
    }

    struct FailingCoverageParser;

    impl FontFaceParser for FailingCoverageParser {
        type Parsed = FailingCoverageFace;

        fn parse(&self, _face: &FontFaceHandle) -> FontServiceResult<Self::Parsed> {
            Ok(FailingCoverageFace)
        }

        fn retained_bytes(&self, _parsed: &Self::Parsed) -> usize {
            1
        }
    }

    #[test]
    fn cached_coverage_propagates_backend_errors() {
        let coverage = CachedFontCoverage::new(FailingCoverageParser, 4, 64)
            .expect("cache limits should be valid");
        let catalog = catalog(1, 44);

        assert_eq!(
            coverage
                .coverage(&catalog, FontFaceId(1), "👩‍💻")
                .unwrap_err(),
            FontServiceError::MissingGlyphCoverage,
        );
    }

    #[test]
    fn zero_capacity_is_rejected() {
        let calls = Arc::new(AtomicUsize::new(0));
        assert!(matches!(
            ParsedFaceCache::new(parser(calls, 16), 0, 64),
            Err(FontServiceError::ResourceLimit)
        ));
        let calls = Arc::new(AtomicUsize::new(0));
        assert!(matches!(
            ParsedFaceCache::new(parser(calls, 16), 4, 0),
            Err(FontServiceError::ResourceLimit)
        ));
    }
}
