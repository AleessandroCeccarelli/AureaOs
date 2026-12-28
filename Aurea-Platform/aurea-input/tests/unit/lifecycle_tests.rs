// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use crate::identity::BackendInstanceId;

fn key() -> DeviceRuntimeKey {
    DeviceRuntimeKey::new(BackendInstanceId(7), 12)
}

#[test]
fn accepts_only_current_generation() {
    let mut manager = DeviceLifecycleManager::new();
    let DeviceLifecycleTransition::Connected(first) = manager.connect(key()) else {
        panic!("expected initial connection");
    };
    assert!(manager.accepts(first));

    let DeviceLifecycleTransition::Reconnected { previous, current } = manager.connect(key())
    else {
        panic!("expected replacement connection");
    };
    assert_eq!(previous, first);
    assert!(!manager.accepts(first));
    assert!(manager.accepts(current));
}

#[test]
fn stale_disconnect_cannot_remove_reconnected_device() {
    let mut manager = DeviceLifecycleManager::new();
    let DeviceLifecycleTransition::Connected(first) = manager.connect(key()) else {
        panic!("expected initial connection");
    };
    let DeviceLifecycleTransition::Reconnected { current, .. } = manager.connect(key()) else {
        panic!("expected replacement connection");
    };

    assert_eq!(
        manager.disconnect(first),
        DeviceLifecycleTransition::UnknownDevice
    );
    assert!(manager.accepts(current));
    assert_eq!(manager.active_count(), 1);
}

#[test]
fn generation_exhaustion_never_reuses_an_instance_id() {
    let mut manager = DeviceLifecycleManager::new();
    manager.generations.insert(key(), u64::MAX);
    assert_eq!(
        manager.connect(key()),
        DeviceLifecycleTransition::GenerationExhausted
    );
    assert_eq!(manager.active_count(), 0);
}

#[test]
fn disconnect_is_idempotently_rejected_after_first_removal() {
    let mut manager = DeviceLifecycleManager::new();
    let DeviceLifecycleTransition::Connected(instance) = manager.connect(key()) else {
        panic!("expected connection");
    };
    assert_eq!(
        manager.disconnect(instance),
        DeviceLifecycleTransition::Disconnected(instance)
    );
    assert_eq!(
        manager.disconnect(instance),
        DeviceLifecycleTransition::UnknownDevice
    );
    assert_eq!(manager.active_count(), 0);
}
