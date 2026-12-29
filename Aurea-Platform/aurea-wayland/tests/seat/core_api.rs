// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::{KeyRepeat, KeyboardModifiers, SeatCapabilities, SeatError, WaylandCoreState};

const KEYMAP: &str = "xkb_keymap { };";

#[test]
fn a_keyboard_needs_a_keymap_first() {
    let mut state = WaylandCoreState::default();
    let keyboard = SeatCapabilities {
        pointer: false,
        keyboard: true,
    };
    assert!(matches!(
        state.set_seat_capabilities(keyboard),
        Err(SeatError::KeyboardNeedsKeymap)
    ));
    state.set_keyboard_keymap(KEYMAP).unwrap();
    assert!(state.set_seat_capabilities(keyboard).is_ok());
}

#[test]
fn a_pointer_needs_nothing_else() {
    let mut state = WaylandCoreState::default();
    let pointer = SeatCapabilities {
        pointer: true,
        keyboard: false,
    };
    assert!(state.set_seat_capabilities(pointer).is_ok());
}

#[test]
fn an_invalid_keymap_changes_nothing() {
    let mut state = WaylandCoreState::default();
    assert!(state.set_keyboard_keymap("").is_err());
    let keyboard = SeatCapabilities {
        pointer: false,
        keyboard: true,
    };
    assert!(state.set_seat_capabilities(keyboard).is_err());
}

#[test]
fn input_without_focus_is_dropped_quietly() {
    let mut state = WaylandCoreState::default();
    state.keyboard_key(1, 30, true);
    state.keyboard_modifiers(KeyboardModifiers {
        depressed: 1,
        ..KeyboardModifiers::default()
    });
    state.pointer_motion(1, 1.0, 1.0);
    state.pointer_button(1, 0x110, true);
    state.pointer_axis(1, true, 10.0);
    state.set_keyboard_repeat(30, 400);
    assert!(state.set_keyboard_focus(None).is_ok());
    assert!(state.set_pointer_focus(None).is_ok());
    let _ = KeyRepeat::default();
}
