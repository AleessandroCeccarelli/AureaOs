// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use std::time::{Duration, Instant};

use aurea_wayland::{
    ActivationOrigin, ActivationTokenStore, IssueError, MAX_ACTIVATION_APP_ID_BYTES,
    MAX_ACTIVATION_TOKENS, MAX_ACTIVATION_TOKENS_PER_CLIENT,
};

use crate::support::{clients, record};

#[test]
fn a_token_works_once() {
    let mut store = ActivationTokenStore::default();
    let now = Instant::now();
    let token = store
        .issue(record(ActivationOrigin::Compositor, true), now)
        .unwrap();
    let redeemed = store.redeem(&token, now).unwrap();
    assert!(redeemed.trusted);
    assert_eq!(redeemed.app_id.as_deref(), Some("org.aurea.Terminal"));
    assert!(store.redeem(&token, now).is_none());
}

#[test]
fn an_unknown_or_empty_token_gives_nothing() {
    let mut store = ActivationTokenStore::default();
    let now = Instant::now();
    assert!(store.redeem("", now).is_none());
    assert!(
        store
            .redeem("0123456789abcdef0123456789abcdef", now)
            .is_none()
    );
}

#[test]
fn a_token_expires() {
    let mut store = ActivationTokenStore::default();
    let now = Instant::now();
    let token = store
        .issue(record(ActivationOrigin::Compositor, true), now)
        .unwrap();
    assert!(
        store
            .redeem(&token, now + Duration::from_secs(16))
            .is_none()
    );
    assert!(store.is_empty());
}

#[test]
fn the_trust_flag_is_kept() {
    let mut store = ActivationTokenStore::default();
    let ids = clients(1);
    let now = Instant::now();
    let token = store
        .issue(record(ActivationOrigin::Client(ids[0].clone()), false), now)
        .unwrap();
    let redeemed = store.redeem(&token, now).unwrap();
    assert!(!redeemed.trusted);
    assert_eq!(redeemed.origin, ActivationOrigin::Client(ids[0].clone()));
}

#[test]
fn one_client_cannot_hold_more_than_its_share() {
    let mut store = ActivationTokenStore::default();
    let ids = clients(2);
    let now = Instant::now();
    for _ in 0..MAX_ACTIVATION_TOKENS_PER_CLIENT {
        store
            .issue(record(ActivationOrigin::Client(ids[0].clone()), false), now)
            .unwrap();
    }
    assert_eq!(
        store.issue(record(ActivationOrigin::Client(ids[0].clone()), false), now),
        Err(IssueError::ClientBudget)
    );
    // Another client is not affected.
    assert!(
        store
            .issue(record(ActivationOrigin::Client(ids[1].clone()), false), now)
            .is_ok()
    );
}

#[test]
fn the_total_number_of_tokens_is_bounded() {
    let mut store = ActivationTokenStore::default();
    let now = Instant::now();
    for _ in 0..MAX_ACTIVATION_TOKENS {
        store
            .issue(record(ActivationOrigin::Compositor, true), now)
            .unwrap();
    }
    assert_eq!(
        store.issue(record(ActivationOrigin::Compositor, true), now),
        Err(IssueError::GlobalBudget)
    );
}

#[test]
fn expired_tokens_free_their_budget() {
    let mut store = ActivationTokenStore::default();
    let now = Instant::now();
    for _ in 0..MAX_ACTIVATION_TOKENS {
        store
            .issue(record(ActivationOrigin::Compositor, true), now)
            .unwrap();
    }
    assert!(
        store
            .issue(
                record(ActivationOrigin::Compositor, true),
                now + Duration::from_secs(20)
            )
            .is_ok()
    );
}

#[test]
fn forgetting_a_client_drops_its_tokens_only() {
    let mut store = ActivationTokenStore::default();
    let ids = clients(1);
    let now = Instant::now();
    let theirs = store
        .issue(record(ActivationOrigin::Client(ids[0].clone()), false), now)
        .unwrap();
    let ours = store
        .issue(record(ActivationOrigin::Compositor, true), now)
        .unwrap();
    store.forget_client(&ids[0]);
    assert!(store.redeem(&theirs, now).is_none());
    assert!(store.redeem(&ours, now).is_some());
}

#[test]
fn a_long_app_id_is_cut_on_a_character_boundary() {
    let mut store = ActivationTokenStore::default();
    let now = Instant::now();
    let mut long = record(ActivationOrigin::Compositor, true);
    long.app_id = Some("è".repeat(MAX_ACTIVATION_APP_ID_BYTES));
    let token = store.issue(long, now).unwrap();
    let app_id = store.redeem(&token, now).unwrap().app_id.unwrap();
    assert!(app_id.len() <= MAX_ACTIVATION_APP_ID_BYTES);
    assert!(app_id.chars().all(|c| c == 'è'));
}
