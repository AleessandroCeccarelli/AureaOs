// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The modifier state.

use aurea_compositor::service::input_bridge::ModifierTracker;

const SHIFT_L: u32 = 42;
const SHIFT_R: u32 = 54;
const CTRL_L: u32 = 29;
const CAPS: u32 = 58;
const LOGO_L: u32 = 125;

#[test]
fn a_held_modifier_is_depressed_until_released() {
    let mut tracker = ModifierTracker::new();
    assert_eq!(tracker.key(CTRL_L, true).unwrap().depressed, 0b100);
    assert_eq!(tracker.key(CTRL_L, false).unwrap().depressed, 0);
}

#[test]
fn two_shifts_hold_until_both_are_released() {
    let mut tracker = ModifierTracker::new();
    tracker.key(SHIFT_L, true);
    assert_eq!(tracker.key(SHIFT_R, true), None);
    assert_eq!(tracker.key(SHIFT_L, false), None);
    assert_eq!(tracker.state().depressed, 1);
    assert_eq!(tracker.key(SHIFT_R, false).unwrap().depressed, 0);
}

#[test]
fn caps_lock_toggles_on_press_only() {
    let mut tracker = ModifierTracker::new();
    assert_eq!(tracker.key(CAPS, true).unwrap().locked, 0b10);
    assert_eq!(tracker.key(CAPS, false), None);
    assert_eq!(tracker.key(CAPS, true).unwrap().locked, 0);
}

#[test]
fn a_plain_key_changes_nothing() {
    let mut tracker = ModifierTracker::new();
    assert_eq!(tracker.key(30, true), None);
    assert_eq!(tracker.key(30, false), None);
}

#[test]
fn the_logo_key_has_its_own_bit() {
    let mut tracker = ModifierTracker::new();
    assert_eq!(tracker.key(LOGO_L, true).unwrap().depressed, 1 << 6);
}
