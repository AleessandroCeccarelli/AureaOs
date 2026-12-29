// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::{KeyboardModifiers, SeatCapabilities};
use wayland_client::protocol::{wl_keyboard::WlKeyboard, wl_pointer::WlPointer, wl_seat::WlSeat};

use crate::{client::Seen, harness::Harness};

const KEYMAP: &str = "xkb_keymap { };";

fn both() -> SeatCapabilities {
    SeatCapabilities {
        pointer: true,
        keyboard: true,
    }
}

fn seat_with_devices(harness: &mut Harness) -> (WlSeat, WlKeyboard, WlPointer) {
    harness.state.set_keyboard_keymap(KEYMAP).unwrap();
    harness.state.set_seat_capabilities(both()).unwrap();
    let seat: WlSeat = harness.bind(5);
    let keyboard = seat.get_keyboard(&harness.qh, ());
    let pointer = seat.get_pointer(&harness.qh, ());
    harness.pump();
    (seat, keyboard, pointer)
}

#[test]
fn a_seat_with_no_devices_advertises_nothing() {
    let mut harness = Harness::new();
    let _seat: WlSeat = harness.bind(5);
    assert!(harness.client.seen.contains(&Seen::SeatCapabilities(0)));
    assert!(
        harness
            .client
            .seen
            .contains(&Seen::SeatName("aurea-seat-0".into()))
    );
}

#[test]
fn asking_for_a_missing_device_is_a_protocol_error() {
    let mut harness = Harness::new();
    let seat: WlSeat = harness.bind(5);
    let _keyboard = seat.get_keyboard(&harness.qh, ());
    let error = harness
        .pump_expecting_error()
        .expect("the server ends the connection");
    assert_eq!(error.object_interface, "wl_seat");
    assert_eq!(error.message, "the seat has no keyboard");
}

#[test]
fn a_new_keyboard_receives_the_keymap_and_repeat_rate() {
    let mut harness = Harness::new();
    let (_seat, _keyboard, _pointer) = seat_with_devices(&mut harness);
    assert!(
        harness
            .client
            .seen
            .contains(&Seen::KeymapSize(KEYMAP.len() as u32 + 1))
    );
    assert!(harness.client.seen.contains(&Seen::KeyboardRepeat {
        rate: 25,
        delay: 600
    }));
}

#[test]
fn capabilities_are_broadcast_when_they_change() {
    let mut harness = Harness::new();
    let _seat: WlSeat = harness.bind(5);
    harness.state.set_keyboard_keymap(KEYMAP).unwrap();
    harness.state.set_seat_capabilities(both()).unwrap();
    harness.pump();
    // pointer (1) | keyboard (2)
    assert!(harness.client.seen.contains(&Seen::SeatCapabilities(3)));
}

#[test]
fn keys_reach_only_the_focused_client_and_carry_a_serial() {
    let mut harness = Harness::new();
    let (_seat, _keyboard, _pointer) = seat_with_devices(&mut harness);
    let (_surface, id) = harness.surface();

    // No focus yet: the key goes nowhere.
    harness.state.keyboard_key(1, 30, true);
    harness.pump();
    assert!(harness.client.last_key_serial().is_none());

    harness.state.set_keyboard_focus(Some(&id)).unwrap();
    harness.state.keyboard_modifiers(KeyboardModifiers {
        depressed: 4,
        ..Default::default()
    });
    harness.state.keyboard_key(2, 30, true);
    harness.state.keyboard_key(3, 30, false);
    harness.pump();

    let seen = &harness.client.seen;
    assert!(seen.iter().any(|s| matches!(s, Seen::KeyboardEnter { .. })));
    assert!(seen.contains(&Seen::Modifiers { depressed: 4 }));
    assert!(seen.iter().any(|s| matches!(
        s,
        Seen::Key {
            key: 30,
            pressed: true,
            ..
        }
    )));
    assert!(seen.iter().any(|s| matches!(
        s,
        Seen::Key {
            key: 30,
            pressed: false,
            ..
        }
    )));

    harness.state.set_keyboard_focus(None).unwrap();
    harness.pump();
    assert!(harness.client.seen.contains(&Seen::KeyboardLeave));
}

#[test]
fn the_pointer_enters_moves_clicks_scrolls_and_leaves() {
    let mut harness = Harness::new();
    let (_seat, _keyboard, _pointer) = seat_with_devices(&mut harness);
    let (_surface, id) = harness.surface();

    harness
        .state
        .set_pointer_focus(Some((&id, 12.5, 7.0)))
        .unwrap();
    harness.state.pointer_motion(10, 20.0, 30.0);
    harness.state.pointer_button(11, 0x110, true);
    harness.state.pointer_axis(12, true, 15.0);
    harness.state.set_pointer_focus(None).unwrap();
    harness.pump();

    let seen = &harness.client.seen;
    assert!(seen.contains(&Seen::PointerEnter { x: 12.5, y: 7.0 }));
    assert!(seen.contains(&Seen::PointerMotion { x: 20.0, y: 30.0 }));
    assert!(seen.iter().any(|s| matches!(
        s,
        Seen::PointerButton {
            button: 0x110,
            pressed: true,
            ..
        }
    )));
    assert!(seen.contains(&Seen::PointerAxis { value: 15.0 }));
    assert!(seen.contains(&Seen::PointerLeave));
}

#[test]
fn focusing_an_unknown_surface_is_refused() {
    let mut harness = Harness::new();
    let (_surface, id) = harness.surface();
    // Destroy the surface, then try to focus it.
    _surface.destroy();
    harness.pump();
    assert!(harness.state.set_keyboard_focus(Some(&id)).is_err());
}
