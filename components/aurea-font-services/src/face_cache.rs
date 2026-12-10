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

    /// Returns an existing parsed face or parses it once and publishes the
    /// immutable result. Parsing is deliberately performed without a lock.
    ///
    /// Concurrent misses may parse the same face more than once; only one
    /// result is published. This avoids serializing expensive parser work.
    pub fn get_or_parse(
        &self,
        generation: CatalogGeneration,
        face: &FontFaceHandle,
    ) -> FontServiceResult<Arc<P::Parsed>> {
        let key = FaceCacheKey {
            generation,
            face_id: face.info().id,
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

        let parsed = Arc::new(self.parser.parse(face)?);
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
