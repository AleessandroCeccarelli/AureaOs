// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Client-owned wl_region resource data and retained immutable snapshots.

use std::sync::{Arc, Mutex};

use crate::WaylandClientId;

use super::{
    RegionAccounting, RegionAccountingError, RegionManager, RegionOperation,
    RegionObjectReservation, RegionSnapshotReservation,
};

/// Immutable region data whose budget lease follows every shared reference.
#[derive(Debug)]
pub(in crate::core) struct RegionSnapshot {
    operations: Vec<RegionOperation>,
    _reservation: RegionSnapshotReservation,
}

impl RegionSnapshot {
    fn new(
        operations: Vec<RegionOperation>,
        reservation: RegionSnapshotReservation,
    ) -> Self {
        Self {
            operations,
            _reservation: reservation,
        }
    }

    pub(in crate::core) fn operations(&self) -> &[RegionOperation] {
        &self.operations
    }
}

/// Data attached to each client-created wl_region.
#[derive(Clone, Debug)]
pub struct RegionObjectData {
    client_id: WaylandClientId,
    manager: Arc<Mutex<RegionManager>>,
    accounting: Arc<RegionAccounting>,
    _reservation: Option<Arc<RegionObjectReservation>>,
    snapshot_cache: Arc<Mutex<Option<(usize, Arc<RegionSnapshot>)>>>,
}

impl RegionObjectData {
    pub(in crate::core) fn new(
        client_id: WaylandClientId,
        accounting: Arc<RegionAccounting>,
        reservation: Option<Arc<RegionObjectReservation>>,
    ) -> Self {
        Self {
            client_id,
            manager: Arc::new(Mutex::new(RegionManager::default())),
            accounting,
            _reservation: reservation,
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

    /// Captures a shared immutable snapshot and reserves its retained budget.
    pub(in crate::core) fn snapshot_shared(
        &self,
    ) -> Result<Arc<RegionSnapshot>, RegionAccountingError> {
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
                return Ok(Arc::clone(snapshot));
            }
        }

        let operations = manager.snapshot();
        let reservation = self
            .accounting
            .reserve_snapshot(self.client_id.clone(), operations.len())?;
        let snapshot = Arc::new(RegionSnapshot::new(operations, reservation));
        *cache = Some((revision, Arc::clone(&snapshot)));
        Ok(snapshot)
    }

    pub(super) fn manager(&self) -> Arc<Mutex<RegionManager>> {
        self.manager.clone()
    }
}
