// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-client accounting for immutable wl_region snapshots.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use crate::WaylandClientId;

/// Maximum number of region operations retained by snapshots for one client.
///
/// This budget is independent from the per-resource operation limit. It counts
/// every distinct immutable snapshot allocation until its last owner is dropped.
pub(in crate::core) const MAX_REGION_SNAPSHOT_OPERATIONS_PER_CLIENT: usize = 65_536;
/// Maximum distinct immutable region snapshots retained by one client.
/// Empty snapshots consume metadata and allocation capacity too.
pub(in crate::core) const MAX_REGION_SNAPSHOTS_PER_CLIENT: usize = 4_096;
/// Maximum live wl_region resources retained by one client.
pub(in crate::core) const MAX_REGION_OBJECTS_PER_CLIENT: usize = 4_096;

#[derive(Clone, Copy, Debug, Default)]
struct Usage {
    operations: usize,
    snapshots: usize,
    regions: usize,
}

/// Shared per-client budget for immutable region snapshots.
#[derive(Debug, Default)]
pub(in crate::core) struct RegionAccounting {
    usage: Mutex<HashMap<WaylandClientId, Usage>>,
}

/// Failure to reserve the retained region snapshot budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::core) struct RegionAccountingError {
    pub requested: usize,
    pub retained: usize,
    pub limit: usize,
}

impl RegionAccounting {
    /// Reserves one live wl_region resource until its final data reference is dropped.
    pub(in crate::core) fn reserve_region(
        self: &Arc<Self>,
        client: WaylandClientId,
    ) -> Result<Arc<RegionObjectReservation>, RegionAccountingError> {
        let mut usage = self.usage.lock().unwrap_or_else(PoisonError::into_inner);
        let current = usage.get(&client).copied().unwrap_or_default();
        let next = current.regions.checked_add(1);
        if next.is_none_or(|value| value > MAX_REGION_OBJECTS_PER_CLIENT) {
            return Err(RegionAccountingError {
                requested: 1,
                retained: current.regions,
                limit: MAX_REGION_OBJECTS_PER_CLIENT,
            });
        }
        usage.entry(client.clone()).or_default().regions = next.unwrap_or(current.regions);
        Ok(Arc::new(RegionObjectReservation {
            accounting: Arc::clone(self),
            client,
        }))
    }

    /// Reserves operation capacity until the returned lease is dropped.
    pub(in crate::core) fn reserve_snapshot(
        self: &Arc<Self>,
        client: WaylandClientId,
        operations: usize,
    ) -> Result<RegionSnapshotReservation, RegionAccountingError> {
        let mut usage = self.usage.lock().unwrap_or_else(PoisonError::into_inner);
        let current = usage.get(&client).copied().unwrap_or_default();
        let next = current.operations.checked_add(operations);
        let next_snapshots = current.snapshots.checked_add(1);

        if next.is_none_or(|value| value > MAX_REGION_SNAPSHOT_OPERATIONS_PER_CLIENT) {
            return Err(RegionAccountingError {
                requested: operations,
                retained: current.operations,
                limit: MAX_REGION_SNAPSHOT_OPERATIONS_PER_CLIENT,
            });
        }
        if next_snapshots.is_none_or(|value| value > MAX_REGION_SNAPSHOTS_PER_CLIENT) {
            return Err(RegionAccountingError {
                requested: 1,
                retained: current.snapshots,
                limit: MAX_REGION_SNAPSHOTS_PER_CLIENT,
            });
        }

        let usage = usage.entry(client.clone()).or_default();
        usage.operations = next.unwrap_or(current.operations);
        usage.snapshots = next_snapshots.unwrap_or(current.snapshots);
        Ok(RegionSnapshotReservation {
            accounting: Arc::clone(self),
            client,
            operations,
        })
    }

    fn release(&self, client: &WaylandClientId, operations: usize) {
        let mut usage = self.usage.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(current) = usage.get_mut(client) else {
            return;
        };

        current.operations = current.operations.saturating_sub(operations);
        current.snapshots = current.snapshots.saturating_sub(1);
        if current.operations == 0 && current.snapshots == 0 && current.regions == 0 {
            usage.remove(client);
        }
    }

    fn release_region(&self, client: &WaylandClientId) {
        let mut usage = self.usage.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(current) = usage.get_mut(client) else {
            return;
        };
        current.regions = current.regions.saturating_sub(1);
        if current.operations == 0 && current.snapshots == 0 && current.regions == 0 {
            usage.remove(client);
        }
    }
}

/// RAII lease keeping one live wl_region resource charged to its owner.
#[derive(Debug)]
pub(in crate::core) struct RegionObjectReservation {
    accounting: Arc<RegionAccounting>,
    client: WaylandClientId,
}

impl Drop for RegionObjectReservation {
    fn drop(&mut self) {
        self.accounting.release_region(&self.client);
    }
}

/// RAII lease keeping one immutable region snapshot and its metadata charged to its owner.
#[derive(Debug)]
pub(in crate::core) struct RegionSnapshotReservation {
    accounting: Arc<RegionAccounting>,
    client: WaylandClientId,
    operations: usize,
}

impl Drop for RegionSnapshotReservation {
    fn drop(&mut self) {
        self.accounting.release(&self.client, self.operations);
    }
}
