// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input-linux
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use aurea_desktop_api::input::BackendInstanceId;

fn key(device_id: u64) -> DeviceRuntimeKey {
    DeviceRuntimeKey::new(BackendInstanceId(7), device_id)
}

#[test]
fn duplicate_connect_is_idempotent() {
    let mut tracker = DeviceGenerationTracker::default();
    let first = tracker.connect(key(12));

    assert_eq!(tracker.connect(key(12)), first);
    assert_eq!(tracker.active_count(), 1);
}

#[test]
fn reconnect_advances_generation_and_rejects_stale_events() {
    let mut tracker = DeviceGenerationTracker::default();
    let first = tracker.connect(key(12));

    assert_eq!(tracker.disconnect(key(12)), Some(first));
    assert!(!tracker.accepts(first));

    let second = tracker.connect(key(12));
    assert_eq!(second.generation, first.generation + 1);
    assert!(!tracker.accepts(first));
    assert!(tracker.accepts(second));
}

#[test]
fn envelopes_are_sequenced_and_stale_generations_are_rejected() {
    let mut tracker = DeviceGenerationTracker::default();
    let first = tracker.connect(key(12));

    let one = tracker.envelope(first, Some(1), "first").unwrap();
    let two = tracker.envelope(first, Some(1), "second").unwrap();
    assert_eq!(one.sequence(), InputEventSequence(1));
    assert_eq!(two.sequence(), InputEventSequence(2));
    assert_eq!(one.frame(), Some(1));

    tracker.disconnect(key(12));
    assert!(tracker.envelope(first, None, "stale").is_none());

    let second = tracker.connect(key(12));
    let fresh = tracker.envelope(second, None, "fresh").unwrap();
    assert_eq!(fresh.sequence(), InputEventSequence(1));
}

#[test]
fn unknown_disconnect_does_not_create_or_advance_identity() {
    let mut tracker = DeviceGenerationTracker::default();
    assert_eq!(tracker.disconnect(key(44)), None);

    let connected = tracker.connect(key(44));
    assert_eq!(connected.generation, 1);
}

#[test]
fn device_generations_are_isolated_by_runtime_key() {
    let mut tracker = DeviceGenerationTracker::default();
    let first = tracker.connect(key(1));
    let other = tracker.connect(key(2));

    assert_eq!(first.generation, 1);
    assert_eq!(other.generation, 1);
    assert_ne!(first.key, other.key);
    assert!(tracker.accepts(first));
    assert!(tracker.accepts(other));
}
