// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use aurea_desktop_api::input::{BackendInstanceId, DeviceRuntimeKey};

fn device(id: u64, generation: u64) -> DeviceInstanceId {
    DeviceInstanceId::new(DeviceRuntimeKey::new(BackendInstanceId(1), id), generation)
}

fn key(usage: u16) -> KeyboardSeatKey {
    KeyboardSeatKey::physical(PhysicalKeyIdentity::new(0x07, usage).unwrap())
}

#[test]
fn two_keyboards_share_one_logical_physical_key_state() {
    let mut seat = KeyboardSeatState::new();
    let first = device(1, 1);
    let second = device(2, 1);
    let key = key(0x04);

    assert_eq!(seat.update(first, key, true), KeyboardTransition::Pressed);
    assert_eq!(
        seat.update(second, key, true),
        KeyboardTransition::SuppressedPress
    );
    assert_eq!(
        seat.update(first, key, false),
        KeyboardTransition::SuppressedRelease
    );
    assert!(seat.is_pressed(key));
    assert_eq!(
        seat.update(second, key, false),
        KeyboardTransition::Released
    );
    assert!(!seat.is_pressed(key));
}

#[test]
fn repeat_is_distinct_from_another_devices_press() {
    let mut seat = KeyboardSeatState::new();
    let device = device(7, 1);
    let key = key(0x04);
    assert_eq!(seat.update(device, key, true), KeyboardTransition::Pressed);
    assert_eq!(seat.update(device, key, true), KeyboardTransition::Repeat);
    assert_eq!(
        seat.update(device, key, false),
        KeyboardTransition::Released
    );
}

#[test]
fn disconnect_releases_only_keys_without_another_owner() {
    let mut seat = KeyboardSeatState::new();
    let first = device(1, 1);
    let second = device(2, 1);
    let a = key(0x04);
    let b = key(0x05);
    seat.update(first, a, true);
    seat.update(first, b, true);
    seat.update(second, b, true);

    assert_eq!(seat.remove_device(first), vec![a]);
    assert!(seat.is_pressed(b));
    assert_eq!(seat.remove_device(second), vec![b]);
    assert!(!seat.is_pressed(b));
}

#[test]
fn snapshots_are_unique_sorted_and_scoped_per_device() {
    let mut seat = KeyboardSeatState::new();
    let first = device(11, 1);
    let second = device(12, 1);
    let a = key(0x04);
    let b = key(0x05);
    let c = key(0x06);

    seat.update(first, b, true);
    seat.update(first, a, true);
    seat.update(second, b, true);
    seat.update(second, c, true);

    assert_eq!(seat.pressed_keys(), vec![a, b, c]);
    assert_eq!(seat.pressed_for_device(first), vec![a, b]);
    assert_eq!(seat.pressed_for_device(second), vec![b, c]);
}

#[test]
fn unmapped_tokens_are_scoped_to_their_device() {
    let mut seat = KeyboardSeatState::new();
    let first = device(1, 1);
    let second = device(2, 1);
    let first_unknown = KeyboardSeatKey::unmapped(first, 9);
    let second_unknown = KeyboardSeatKey::unmapped(second, 9);

    assert_eq!(
        seat.update(first, first_unknown, true),
        KeyboardTransition::Pressed
    );
    assert_eq!(
        seat.update(second, second_unknown, true),
        KeyboardTransition::Pressed
    );
    assert_eq!(seat.pressed_keys().len(), 2);
    assert_eq!(
        seat.update(first, first_unknown, false),
        KeyboardTransition::Released
    );
    assert!(seat.is_pressed(second_unknown));
}

#[test]
fn unmapped_token_from_another_device_is_rejected() {
    let mut seat = KeyboardSeatState::new();
    let first = device(1, 1);
    let second = device(2, 1);
    let foreign_key = KeyboardSeatKey::unmapped(first, 44);

    assert_eq!(
        seat.update(second, foreign_key, true),
        KeyboardTransition::InvalidKeyScope
    );
    assert!(seat.pressed_keys().is_empty());
}

#[test]
fn old_connection_generation_cannot_release_replacement_ownership() {
    let mut seat = KeyboardSeatState::new();
    let old = device(77, 1);
    let current = device(77, 2);
    let key = key(0x04);

    assert_eq!(seat.update(old, key, true), KeyboardTransition::Pressed);
    assert_eq!(seat.remove_device(old), vec![key]);
    assert_eq!(seat.update(current, key, true), KeyboardTransition::Pressed);
    assert_eq!(
        seat.update(old, key, false),
        KeyboardTransition::UnmatchedRelease
    );
    assert!(seat.owns_key(current, key));
    assert_eq!(
        seat.update(current, key, false),
        KeyboardTransition::Released
    );
}

#[test]
fn unmatched_release_does_not_change_seat_state() {
    let mut seat = KeyboardSeatState::new();
    assert_eq!(
        seat.update(device(1, 1), key(0x04), false),
        KeyboardTransition::UnmatchedRelease
    );
    assert!(seat.pressed_keys().is_empty());
}
