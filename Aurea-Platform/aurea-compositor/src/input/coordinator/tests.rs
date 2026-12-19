// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Focused lifecycle tests for the unified interaction coordinator.

use super::*;

fn key(device: u64, sequence: u64) -> InteractionKey {
    InteractionKey {
        device: aurea_desktop_api::input::InputDeviceId(device),
        sequence,
    }
}

#[test]
fn ownership_is_stable_until_sequence_finishes() {
    let mut coordinator = InteractionCoordinator::new();
    let contact = key(1, 4);

    coordinator
        .begin(contact, InputSource::Touchscreen, InteractionOwner::Desktop)
        .unwrap();

    assert_eq!(
        coordinator.update(contact, InputSource::Touchscreen),
        Ok(InteractionOwner::Desktop)
    );
    assert_eq!(
        coordinator.begin(
            contact,
            InputSource::Touchscreen,
            InteractionOwner::Application
        ),
        Err(CoordinatorError::AlreadyActive)
    );
    assert_eq!(
        coordinator.finish(contact, InputSource::Touchscreen),
        Ok(InteractionOwner::Desktop)
    );
    assert_eq!(coordinator.active_count(), 0);
}

#[test]
fn provider_mismatch_does_not_finish_sequence() {
    let mut coordinator = InteractionCoordinator::new();
    let contact = key(2, 8);

    coordinator
        .begin(contact, InputSource::Pen, InteractionOwner::Application)
        .unwrap();

    assert_eq!(
        coordinator.finish(contact, InputSource::Touchscreen),
        Err(CoordinatorError::SourceMismatch)
    );
    assert!(coordinator.contains(contact));
}

#[test]
fn device_cancellation_preserves_other_devices() {
    let mut coordinator = InteractionCoordinator::new();
    let first = key(10, 0);
    let second = key(11, 0);

    coordinator
        .begin(
            first,
            InputSource::Touchscreen,
            InteractionOwner::Application,
        )
        .unwrap();
    coordinator
        .begin(second, InputSource::Mouse, InteractionOwner::Desktop)
        .unwrap();

    assert_eq!(coordinator.cancel_device(first.device), 1);
    assert!(!coordinator.contains(first));
    assert!(coordinator.contains(second));
}

#[test]
fn session_cancellation_clears_all_sequences() {
    let mut coordinator = InteractionCoordinator::new();
    coordinator
        .begin(key(20, 1), InputSource::Touchpad, InteractionOwner::System)
        .unwrap();
    coordinator
        .begin(key(21, 2), InputSource::Pen, InteractionOwner::Application)
        .unwrap();

    assert_eq!(coordinator.cancel_all(), 2);
    assert_eq!(coordinator.active_count(), 0);
}
