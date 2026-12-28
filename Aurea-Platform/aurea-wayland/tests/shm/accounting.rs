// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::shm::accounting::{AccountingError, ShmAccounting};
use aurea_wayland::shm::{MAX_SHM_BYTES_PER_CLIENT, MAX_SHM_POOL_BYTES, MAX_SHM_POOLS_PER_CLIENT};
use std::sync::Arc;

use crate::support;

const MIB: u64 = 1024 * 1024;

#[test]
fn a_reservation_is_given_back_when_it_is_dropped() {
    let accounting = Arc::new(ShmAccounting::default());
    let client = support::client_id();
    let reservation = accounting.reserve_pool(&client, 4 * MIB).unwrap();
    assert_eq!(accounting.bytes_of(&client), 4 * MIB);
    assert_eq!(accounting.pools_of(&client), 1);
    drop(reservation);
    assert_eq!(accounting.bytes_of(&client), 0);
    assert_eq!(accounting.pools_of(&client), 0);
}

#[test]
fn a_single_pool_and_the_whole_client_are_bounded() {
    let accounting = Arc::new(ShmAccounting::default());
    let client = support::client_id();
    assert_eq!(
        accounting
            .reserve_pool(&client, MAX_SHM_POOL_BYTES + 1)
            .unwrap_err(),
        AccountingError::PoolTooLarge
    );
    let _a = accounting
        .reserve_pool(&client, MAX_SHM_POOL_BYTES)
        .unwrap();
    let _b = accounting
        .reserve_pool(&client, MAX_SHM_POOL_BYTES)
        .unwrap();
    assert_eq!(MAX_SHM_POOL_BYTES * 2, MAX_SHM_BYTES_PER_CLIENT);
    assert_eq!(
        accounting.reserve_pool(&client, 1).unwrap_err(),
        AccountingError::ClientMemoryExceeded
    );
}

#[test]
fn the_pool_count_is_bounded() {
    let accounting = Arc::new(ShmAccounting::default());
    let client = support::client_id();
    let held: Vec<_> = (0..MAX_SHM_POOLS_PER_CLIENT)
        .map(|_| accounting.reserve_pool(&client, 1).unwrap())
        .collect();
    assert_eq!(
        accounting.reserve_pool(&client, 1).unwrap_err(),
        AccountingError::TooManyPools
    );
    drop(held);
    assert!(accounting.reserve_pool(&client, 1).is_ok());
}

#[test]
fn clients_do_not_share_a_budget() {
    let accounting = Arc::new(ShmAccounting::default());
    let ids = support::clients(2);
    let (a, b) = (&ids[0], &ids[1]);
    let _full = accounting.reserve_pool(a, MAX_SHM_POOL_BYTES).unwrap();
    let _more = accounting.reserve_pool(a, MAX_SHM_POOL_BYTES).unwrap();
    assert!(accounting.reserve_pool(b, MAX_SHM_POOL_BYTES).is_ok());
}

#[test]
fn growing_a_pool_books_only_the_difference_and_respects_the_budget() {
    let accounting = Arc::new(ShmAccounting::default());
    let client = support::client_id();
    let mut pool = accounting.reserve_pool(&client, 10 * MIB).unwrap();
    pool.grow_to(30 * MIB).unwrap();
    assert_eq!(accounting.bytes_of(&client), 30 * MIB);
    let _other = accounting
        .reserve_pool(&client, MAX_SHM_POOL_BYTES)
        .unwrap();
    let _small = accounting.reserve_pool(&client, 100 * MIB).unwrap();
    assert_eq!(
        pool.grow_to(MAX_SHM_POOL_BYTES).unwrap_err(),
        AccountingError::ClientMemoryExceeded
    );
    drop(pool);
    assert_eq!(accounting.bytes_of(&client), MAX_SHM_POOL_BYTES + 100 * MIB);
}
