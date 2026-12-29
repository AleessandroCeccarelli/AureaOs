// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Client-owned wl_region resource data.

use std::sync::{Arc, Mutex};

use crate::WaylandClientId;

use super::{RegionManager, RegionOperation};

/// Data attached to each client-created wl_region.
#[derive(Clone, Debug)]
pub struct RegionObjectData {
    client_id: WaylandClientId,
    manager: Arc<Mutex<RegionManager>>,
    snapshot_cache: Arc<Mutex<Option<(usize, Arc<[RegionOperation]>)>>>,
}

impl RegionObjectData {
    pub(in crate::core) fn new(client_id: WaylandClientId) -> Self {
        Self {
            client_id,
            manager: Arc::new(Mutex::new(RegionManager::default())),
            snapshot_cache: Arc::new(Mutex::new(None)),
        }
    }

    /// Returns the server-assigned owner identity for this region.
    pub fn client_id(&self) -> &WaylandClientId {
        &self.client_id
    }

    /// Returns an immutable copy of the ordered region operations.
    pub fn snapshot(&self) -> Vec<RegionOperation> {
        self.manager
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .snapshot()
    }

    /// Captures one shared immutable region snapshot for surface state.
    pub(in crate::core) fn snapshot_shared(&self) -> Arc<[RegionOperation]> {
        let manager = self
            .manager
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let revision = manager.len();

        let mut cache = self
            .snapshot_cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((cached_revision, snapshot)) = cache.as_ref() {
            if *cached_revision == revision {
                return Arc::clone(snapshot);
            }
        }

        let snapshot: Arc<[RegionOperation]> = Arc::from(manager.snapshot());
        *cache = Some((revision, Arc::clone(&snapshot)));
        snapshot
    }

    pub(super) fn manager(&self) -> Arc<Mutex<RegionManager>> {
        self.manager.clone()
    }
}
