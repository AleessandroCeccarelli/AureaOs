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
#[path = "../tests/unit/face_cache_tests.rs"]
mod tests;
