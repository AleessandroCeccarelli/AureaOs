// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! One shared-memory pool, shared by every buffer cut from it.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, AtomicUsize, Ordering},
};

use super::{
    accounting::{AccountingError, ShmReservation},
    limits::MAX_SHM_BUFFERS_PER_POOL,
    storage::{ShmStorage, StorageError},
};

/// Why a pool could not grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoolResizeError {
    /// A pool never shrinks.
    Shrink,
    /// The file is shorter than the new size.
    FileTooSmall,
    Budget(AccountingError),
}

/// A pool's file, size and budget. It outlives `wl_shm_pool.destroy` for as
/// long as a buffer still needs it.
#[derive(Debug)]
pub struct ShmPool {
    storage: ShmStorage,
    size: AtomicU64,
    reservation: Mutex<ShmReservation>,
    buffers: AtomicUsize,
}

impl ShmPool {
    pub fn new(storage: ShmStorage, size: u64, reservation: ShmReservation) -> Arc<Self> {
        Arc::new(Self {
            storage,
            size: AtomicU64::new(size),
            reservation: Mutex::new(reservation),
            buffers: AtomicUsize::new(0),
        })
    }

    pub fn size(&self) -> u64 {
        self.size.load(Ordering::Acquire)
    }

    #[cfg(test)]
    pub fn buffer_count(&self) -> usize {
        self.buffers.load(Ordering::Acquire)
    }

    pub(super) fn storage(&self) -> &ShmStorage {
        &self.storage
    }

    /// Grows the pool to `new_size` bytes (`wl_shm_pool.resize`).
    pub fn grow_to(&self, new_size: u64) -> Result<(), PoolResizeError> {
        if new_size < self.size() {
            return Err(PoolResizeError::Shrink);
        }
        self.storage
            .ensure_len(new_size)
            .map_err(|error| match error {
                StorageError::TooSmall | StorageError::Truncated => PoolResizeError::FileTooSmall,
                StorageError::NotRegularFile | StorageError::Io => PoolResizeError::FileTooSmall,
            })?;
        self.reservation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .grow_to(new_size)
            .map_err(PoolResizeError::Budget)?;
        self.size.fetch_max(new_size, Ordering::AcqRel);
        Ok(())
    }

    /// Counts one more buffer, or `None` when the pool is full. The slot
    /// frees itself when the buffer goes away.
    pub fn acquire_buffer_slot(self: &Arc<Self>) -> Option<ShmBufferSlot> {
        self.buffers
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |count| {
                (count < MAX_SHM_BUFFERS_PER_POOL).then_some(count + 1)
            })
            .ok()?;
        Some(ShmBufferSlot {
            pool: Arc::clone(self),
        })
    }
}

/// One counted buffer of a pool; also keeps the pool alive.
#[derive(Debug)]
pub struct ShmBufferSlot {
    pool: Arc<ShmPool>,
}

impl ShmBufferSlot {
    pub fn pool(&self) -> &Arc<ShmPool> {
        &self.pool
    }
}

impl Drop for ShmBufferSlot {
    fn drop(&mut self) {
        self.pool.buffers.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Object data of a `wl_shm_pool`. A pool the client was refused (and killed
/// for) still needs an object, so the pool may be absent.
#[derive(Debug, Default)]
pub struct ShmPoolObjectData {
    pool: Option<Arc<ShmPool>>,
}

impl ShmPoolObjectData {
    pub(super) fn live(pool: Arc<ShmPool>) -> Self {
        Self { pool: Some(pool) }
    }

    pub(super) fn refused() -> Self {
        Self::default()
    }

    pub(super) fn pool(&self) -> Option<&Arc<ShmPool>> {
        self.pool.as_ref()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/shm_pool_tests.rs"]
mod tests;
