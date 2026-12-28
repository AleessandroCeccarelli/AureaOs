// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-client memory and pool budgets.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::WaylandClientId;

use super::limits::{MAX_SHM_BYTES_PER_CLIENT, MAX_SHM_POOL_BYTES, MAX_SHM_POOLS_PER_CLIENT};

/// Which budget a request would exceed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountingError {
    PoolTooLarge,
    TooManyPools,
    ClientMemoryExceeded,
}

#[derive(Debug, Default, Clone, Copy)]
struct Usage {
    bytes: u64,
    pools: usize,
}

/// What every client currently holds. Shared by the manager and the pools.
#[derive(Debug, Default)]
pub struct ShmAccounting {
    clients: Mutex<HashMap<WaylandClientId, Usage>>,
}

impl ShmAccounting {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<WaylandClientId, Usage>> {
        self.clients
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Books one pool of `bytes`. The returned guard gives it back on drop,
    /// so a disconnect needs no special handling.
    pub fn reserve_pool(
        self: &Arc<Self>,
        client: &WaylandClientId,
        bytes: u64,
    ) -> Result<ShmReservation, AccountingError> {
        if bytes > MAX_SHM_POOL_BYTES {
            return Err(AccountingError::PoolTooLarge);
        }
        let mut clients = self.lock();
        let usage = clients.entry(client.clone()).or_default();
        if usage.pools >= MAX_SHM_POOLS_PER_CLIENT {
            return Err(AccountingError::TooManyPools);
        }
        if usage.bytes.saturating_add(bytes) > MAX_SHM_BYTES_PER_CLIENT {
            return Err(AccountingError::ClientMemoryExceeded);
        }
        usage.bytes += bytes;
        usage.pools += 1;
        Ok(ShmReservation {
            accounting: Arc::clone(self),
            client: client.clone(),
            bytes,
        })
    }

    /// Bytes currently booked for `client`.
    #[cfg(test)]
    pub fn bytes_of(&self, client: &WaylandClientId) -> u64 {
        self.lock().get(client).map_or(0, |usage| usage.bytes)
    }

    /// Pools currently booked for `client`.
    #[cfg(test)]
    pub fn pools_of(&self, client: &WaylandClientId) -> usize {
        self.lock().get(client).map_or(0, |usage| usage.pools)
    }

    /// Drops the idle entry of a disconnected client; used entries stay until
    /// their resources are destroyed.
    pub fn forget_idle(&self, client: &WaylandClientId) {
        let mut clients = self.lock();
        if clients.get(client).is_some_and(|usage| usage.pools == 0) {
            clients.remove(client);
        }
    }
}

/// One pool's booking. Dropping it returns the memory and the pool slot.
#[derive(Debug)]
pub struct ShmReservation {
    accounting: Arc<ShmAccounting>,
    client: WaylandClientId,
    bytes: u64,
}

impl ShmReservation {
    /// Raises the booking to `new_bytes` (a pool only ever grows).
    pub fn grow_to(&mut self, new_bytes: u64) -> Result<(), AccountingError> {
        if new_bytes > MAX_SHM_POOL_BYTES {
            return Err(AccountingError::PoolTooLarge);
        }
        let extra = new_bytes.saturating_sub(self.bytes);
        let mut clients = self.accounting.lock();
        let usage = clients.entry(self.client.clone()).or_default();
        if usage.bytes.saturating_add(extra) > MAX_SHM_BYTES_PER_CLIENT {
            return Err(AccountingError::ClientMemoryExceeded);
        }
        usage.bytes += extra;
        self.bytes = self.bytes.max(new_bytes);
        Ok(())
    }
}

impl Drop for ShmReservation {
    fn drop(&mut self) {
        let mut clients = self.accounting.lock();
        if let Some(usage) = clients.get_mut(&self.client) {
            usage.bytes = usage.bytes.saturating_sub(self.bytes);
            usage.pools = usage.pools.saturating_sub(1);
            if usage.pools == 0 {
                clients.remove(&self.client);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/shm_accounting_tests.rs"]
mod tests;
