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

#[derive(Clone, Copy, Debug, Default)]
struct Usage {
    operations: usize,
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
    /// Reserves operation capacity until the returned lease is dropped.
    pub(in crate::core) fn reserve_snapshot(
        self: &Arc<Self>,
        client: WaylandClientId,
        operations: usize,
    ) -> Result<RegionSnapshotReservation, RegionAccountingError> {
        let mut usage = self.usage.lock().unwrap_or_else(PoisonError::into_inner);
        let current = usage.get(&client).copied().unwrap_or_default();
        let next = current.operations.checked_add(operations);

        if next.is_none_or(|value| value > MAX_REGION_SNAPSHOT_OPERATIONS_PER_CLIENT) {
            return Err(RegionAccountingError {
                requested: operations,
                retained: current.operations,
                limit: MAX_REGION_SNAPSHOT_OPERATIONS_PER_CLIENT,
            });
        }

        usage.entry(client.clone()).or_default().operations = next.unwrap_or(current.operations);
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
        if current.operations == 0 {
            usage.remove(client);
        }
    }
}

/// RAII lease keeping one immutable region snapshot charged to its owner.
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
