// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Shared Font Services

use std::time::{Duration, Instant};

use crate::{FontCatalogRefreshCoordinator, FontServiceError};

#[test]
fn burst_of_invalidations_is_coalesced_until_the_latest_deadline() {
    let coordinator = FontCatalogRefreshCoordinator::new(Duration::from_millis(40));
    let start = Instant::now();

    coordinator.request_refresh(start).unwrap();
    coordinator
        .request_refresh(start + Duration::from_millis(10))
        .unwrap();

    assert!(
        coordinator
            .begin_due_refresh(start + Duration::from_millis(49))
            .unwrap()
            .is_none()
    );

    let ticket = coordinator
        .begin_due_refresh(start + Duration::from_millis(50))
        .unwrap()
        .unwrap();
    coordinator
        .complete_refresh(ticket, true, start + Duration::from_millis(51))
        .unwrap();

    assert!(!coordinator.has_pending_refresh().unwrap());
}

#[test]
fn invalidation_during_refresh_remains_pending_after_completion() {
    let coordinator = FontCatalogRefreshCoordinator::new(Duration::from_millis(20));
    let start = Instant::now();

    coordinator.request_refresh(start).unwrap();
    let first = coordinator
        .begin_due_refresh(start + Duration::from_millis(20))
        .unwrap()
        .unwrap();

    coordinator
        .request_refresh(start + Duration::from_millis(25))
        .unwrap();
    coordinator
        .complete_refresh(first, true, start + Duration::from_millis(26))
        .unwrap();

    assert!(coordinator.has_pending_refresh().unwrap());
    assert!(
        coordinator
            .begin_due_refresh(start + Duration::from_millis(44))
            .unwrap()
            .is_none()
    );

    let second = coordinator
        .begin_due_refresh(start + Duration::from_millis(45))
        .unwrap()
        .unwrap();
    coordinator
        .complete_refresh(second, true, start + Duration::from_millis(46))
        .unwrap();

    assert!(!coordinator.has_pending_refresh().unwrap());
}

#[test]
fn failed_refresh_remains_pending_and_is_deferred() {
    let coordinator = FontCatalogRefreshCoordinator::new(Duration::from_millis(30));
    let start = Instant::now();

    coordinator.request_refresh(start).unwrap();
    let ticket = coordinator
        .begin_due_refresh(start + Duration::from_millis(30))
        .unwrap()
        .unwrap();
    coordinator
        .complete_refresh(ticket, false, start + Duration::from_millis(31))
        .unwrap();

    assert!(coordinator.has_pending_refresh().unwrap());
    assert!(
        coordinator
            .begin_due_refresh(start + Duration::from_millis(60))
            .unwrap()
            .is_none()
    );

    assert!(
        coordinator
            .begin_due_refresh(start + Duration::from_millis(61))
            .unwrap()
            .is_some()
    );
}

#[test]
fn failed_refresh_does_not_shorten_newer_invalidation_deadline() {
    let coordinator = FontCatalogRefreshCoordinator::new(Duration::from_millis(30));
    let start = Instant::now();

    coordinator.request_refresh(start).unwrap();
    let ticket = coordinator
        .begin_due_refresh(start + Duration::from_millis(30))
        .unwrap()
        .unwrap();

    coordinator
        .request_refresh(start + Duration::from_millis(40))
        .unwrap();
    coordinator
        .complete_refresh(ticket, false, start + Duration::from_millis(45))
        .unwrap();

    assert_eq!(
        coordinator.next_deadline().unwrap(),
        Some(start + Duration::from_millis(75))
    );
    assert!(
        coordinator
            .begin_due_refresh(start + Duration::from_millis(74))
            .unwrap()
            .is_none()
    );

    let retry = coordinator
        .begin_due_refresh(start + Duration::from_millis(75))
        .unwrap()
        .unwrap();
    coordinator
        .complete_refresh(retry, true, start + Duration::from_millis(71))
        .unwrap();
    assert!(!coordinator.has_pending_refresh().unwrap());
}

#[test]
fn only_one_refresh_ticket_can_be_in_flight() {
    let coordinator = FontCatalogRefreshCoordinator::new(Duration::ZERO);
    let now = Instant::now();

    coordinator.request_refresh(now).unwrap();
    let ticket = coordinator.begin_due_refresh(now).unwrap().unwrap();

    assert!(coordinator.begin_due_refresh(now).unwrap().is_none());
    coordinator.complete_refresh(ticket, true, now).unwrap();
}

#[test]
fn stale_or_reused_ticket_is_rejected() {
    let coordinator = FontCatalogRefreshCoordinator::new(Duration::ZERO);
    let now = Instant::now();

    coordinator.request_refresh(now).unwrap();
    let ticket = coordinator.begin_due_refresh(now).unwrap().unwrap();
    coordinator.complete_refresh(ticket, true, now).unwrap();

    assert_eq!(
        coordinator.complete_refresh(ticket, true, now).unwrap_err(),
        FontServiceError::InvalidRefreshTicket
    );
}

#[test]
fn worker_can_observe_deadline_and_it_moves_with_new_invalidations() {
    let coordinator = FontCatalogRefreshCoordinator::new(Duration::from_millis(25));
    let start = Instant::now();

    assert_eq!(coordinator.next_deadline().unwrap(), None);
    coordinator.request_refresh(start).unwrap();
    assert_eq!(
        coordinator.next_deadline().unwrap(),
        Some(start + Duration::from_millis(25))
    );

    coordinator
        .request_refresh(start + Duration::from_millis(10))
        .unwrap();
    assert_eq!(
        coordinator.next_deadline().unwrap(),
        Some(start + Duration::from_millis(35))
    );

    let ticket = coordinator
        .begin_due_refresh(start + Duration::from_millis(35))
        .unwrap()
        .unwrap();
    assert_eq!(coordinator.next_deadline().unwrap(), None);
    coordinator
        .complete_refresh(ticket, true, start + Duration::from_millis(36))
        .unwrap();
    assert_eq!(coordinator.next_deadline().unwrap(), None);
}
