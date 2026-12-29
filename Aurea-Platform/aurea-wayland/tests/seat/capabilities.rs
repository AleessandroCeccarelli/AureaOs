// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::SeatCapabilities;
use wayland_server::protocol::wl_seat::Capability;

#[test]
fn nothing_is_advertised_by_default() {
    assert_eq!(
        SeatCapabilities::default().to_protocol(),
        Capability::empty()
    );
}

#[test]
fn pointer_and_keyboard_map_to_their_bits() {
    let both = SeatCapabilities {
        pointer: true,
        keyboard: true,
    };
    assert_eq!(
        both.to_protocol(),
        Capability::Pointer | Capability::Keyboard
    );
    let only_keyboard = SeatCapabilities {
        pointer: false,
        keyboard: true,
    };
    assert_eq!(only_keyboard.to_protocol(), Capability::Keyboard);
}
