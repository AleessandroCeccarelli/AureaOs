// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Atomic publication of immutable font catalog generations.

const MAX_CATALOG_SUBSCRIBERS: usize = 256;

use std::sync::{
    Arc, Mutex, RwLock,
    mpsc::{self, Receiver, SyncSender, TrySendError},
};

use crate::{
    catalog::FontCatalog,
    error::{FontServiceError, FontServiceResult},
    face::CatalogGeneration,
};

/// Shared catalog pointer for consumers that need to observe live inventory
/// refreshes without seeing a partially built catalog.
pub struct FontCatalogStore {
    current: RwLock<Arc<FontCatalog>>,
    refresh_gate: Mutex<()>,
    subscribers: Mutex<Vec<Box<dyn Fn(CatalogGeneration) -> bool + Send + Sync>>>,
}

impl FontCatalogStore {
    /// Create a store from the first fully validated catalog snapshot.
    pub fn new(initial: FontCatalog) -> Self {
        Self {
            current: RwLock::new(Arc::new(initial)),
            refresh_gate: Mutex::new(()),
            subscribers: Mutex::new(Vec::new()),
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

    /// Build and publish the next generation as one serialized refresh.
    ///
    /// The refresh gate prevents concurrent refreshes from selecting the same
    /// generation. Discovery, file I/O and validation happen without holding
    /// the catalog pointer lock, so readers continue using the old snapshot.
    /// A failed build leaves the currently published catalog untouched.
    pub fn refresh(
        &self,
        build: impl FnOnce(CatalogGeneration) -> FontServiceResult<FontCatalog>,
    ) -> FontServiceResult<CatalogGeneration> {
        let _refresh = self
            .refresh_gate
            .lock()
            .map_err(|_| FontServiceError::RefreshLockUnavailable)?;
        let current_generation = self.snapshot()?.generation();
        let next_generation = CatalogGeneration(
            current_generation
                .0
                .checked_add(1)
                .ok_or(FontServiceError::CatalogGenerationExhausted)?,
        );
        let next = build(next_generation)?;
        if next.generation() != next_generation {
            return Err(FontServiceError::CatalogGenerationNotNewer);
        }
        self.publish(next)
    }

    /// Refresh the complete curated-plus-platform inventory in one transaction.
    ///
    /// The platform source is enumerated and validated while readers continue
    /// using the current immutable snapshot. The new snapshot becomes visible
    /// only after the curated manifest and the complete platform source have
    /// both been ingested successfully.
    pub fn refresh_with_source(
        &self,
        curated_root: &std::path::Path,
        source: &dyn crate::catalog::FontCatalogSource,
    ) -> FontServiceResult<CatalogGeneration> {
        self.refresh(|generation| FontCatalog::load_with_source(curated_root, generation, source))
    }

    /// Subscribe to catalog invalidations; the current generation is sent first.
    ///
    /// The one-slot queue coalesces bursts: if a consumer is behind, an already
    /// queued invalidation is sufficient because consumers always reload the
    /// latest immutable snapshot rather than applying deltas.
    pub fn subscribe(&self) -> FontServiceResult<Receiver<CatalogGeneration>> {
        self.subscribe_mapped(|generation| generation)
    }

    /// Register a bounded mapped subscription without creating a bridge thread.
    ///
    /// The mapper is invoked synchronously during publication and must remain
    /// cheap and non-blocking. A full queue retains its pending notification;
    /// that notification still causes the consumer to fetch the latest snapshot.
    pub fn subscribe_mapped<T, F>(&self, map: F) -> FontServiceResult<Receiver<T>>
    where
        T: Send + 'static,
        F: Fn(CatalogGeneration) -> T + Send + Sync + 'static,
    {
        let (sender, receiver) = mpsc::sync_channel(1);
        let map = Arc::new(map);
        let callback_map = Arc::clone(&map);
        let callback_sender: SyncSender<T> = sender.clone();
        let callback = Box::new(move |generation| {
            match callback_sender.try_send(callback_map(generation)) {
                Ok(()) | Err(TrySendError::Full(_)) => true,
                Err(TrySendError::Disconnected(_)) => false,
            }
        });

        // Keep the catalog read lock until registration is complete. A publish
        // therefore cannot slip between the initial generation and subscription.
        let current = self
            .current
            .read()
            .map_err(|_| FontServiceError::CatalogLockUnavailable)?;
        let generation = current.generation();
        let mut subscribers = self
            .subscribers
            .lock()
            .map_err(|_| FontServiceError::CatalogLockUnavailable)?;
        if subscribers.len() >= MAX_CATALOG_SUBSCRIBERS {
            return Err(FontServiceError::ResourceLimit);
        }
        sender
            .send(map(generation))
            .map_err(|_| FontServiceError::CatalogUnavailable)?;
        subscribers.push(callback);
        Ok(receiver)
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
        if let Ok(mut subscribers) = self.subscribers.lock() {
            subscribers.retain(|subscriber| subscriber(generation));
        }
        Ok(generation)
    }
}
