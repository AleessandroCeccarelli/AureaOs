// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::shm::pool::{PoolResizeError, ShmPool};
use aurea_wayland::shm::{
    MAX_SHM_BUFFERS_PER_POOL, accounting::ShmAccounting, storage::ShmStorage,
};
use std::sync::Arc;

use crate::support;

fn pool(bytes: usize, announced: u64) -> (Arc<ShmPool>, std::fs::File) {
    let accounting = Arc::new(ShmAccounting::default());
    let reservation = accounting
        .reserve_pool(&support::client_id(), announced)
        .unwrap();
    let (fd, handle) = support::pool_fd(&vec![0_u8; bytes]);
    let storage = ShmStorage::new(fd, announced).unwrap();
    (ShmPool::new(storage, announced, reservation), handle)
}

#[test]
fn a_pool_grows_but_never_shrinks() {
    let (pool, handle) = pool(64, 32);
    assert_eq!(pool.grow_to(16), Err(PoolResizeError::Shrink));
    assert_eq!(pool.grow_to(128), Err(PoolResizeError::FileTooSmall));
    handle.set_len(128).unwrap();
    pool.grow_to(128).unwrap();
    assert_eq!(pool.size(), 128);
}

#[test]
fn buffer_slots_are_bounded_and_freed_on_drop() {
    let (pool, _handle) = pool(16, 16);
    let slots: Vec<_> = (0..MAX_SHM_BUFFERS_PER_POOL)
        .map(|_| pool.acquire_buffer_slot().unwrap())
        .collect();
    assert_eq!(pool.buffer_count(), MAX_SHM_BUFFERS_PER_POOL);
    assert!(pool.acquire_buffer_slot().is_none());
    drop(slots);
    assert_eq!(pool.buffer_count(), 0);
    assert!(pool.acquire_buffer_slot().is_some());
}
