// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Atomic publication of immutable font catalog generations.

use std::sync::{Arc, RwLock};

use crate::{
    catalog::FontCatalog,
    error::{FontServiceError, FontServiceResult},
    face::CatalogGeneration,
};

/// Shared catalog pointer for consumers that need to observe live inventory
/// refreshes without seeing a partially built catalog.
#[derive(Debug)]
pub struct FontCatalogStore {
    current: RwLock<Arc<FontCatalog>>,
}

impl FontCatalogStore {
    /// Create a store from the first fully validated catalog snapshot.
    pub fn new(initial: FontCatalog) -> Self {
        Self {
            current: RwLock::new(Arc::new(initial)),
        }
    }

    /// Acquire a cheap immutable snapshot. Existing snapshots remain valid
    /// after a newer generation is published.
    pub fn snapshot(&self) -> FontServiceResult<Arc<FontCatalog>> {
        self.current
            .read()
            .map(|catalog| Arc::clone(&catalog))
            .map_err(|_| FontServiceError::CatalogLockUnavailable)
    }

    /// Publish only a strictly newer, fully built catalog generation.
    ///
    /// Callers must perform discovery, parsing and validation before calling
    /// this method. The write lock protects only the pointer replacement.
    pub fn publish(&self, next: FontCatalog) -> FontServiceResult<CatalogGeneration> {
        let mut current = self
            .current
            .write()
            .map_err(|_| FontServiceError::CatalogLockUnavailable)?;
        if next.generation() <= current.generation() {
            return Err(FontServiceError::CatalogGenerationNotNewer);
        }
        let generation = next.generation();
        *current = Arc::new(next);
        Ok(generation)
    }
}
