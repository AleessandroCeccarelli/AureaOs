// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::WaylandOutputTransform as T;
use wayland_server::protocol::wl_output::Transform;

#[test]
fn only_quarter_turns_swap_axes() {
    assert!(!T::Normal.swaps_axes());
    assert!(T::Rotate90.swaps_axes());
    assert!(!T::Rotate180.swaps_axes());
    assert!(T::Rotate270.swaps_axes());
    assert!(!T::Flipped.swaps_axes());
    assert!(T::Flipped90.swaps_axes());
    assert!(!T::Flipped180.swaps_axes());
    assert!(T::Flipped270.swaps_axes());
}

#[test]
fn maps_to_the_protocol_values() {
    assert_eq!(T::Normal.to_protocol(), Transform::Normal);
    assert_eq!(T::Rotate90.to_protocol(), Transform::_90);
    assert_eq!(T::Flipped270.to_protocol(), Transform::Flipped270);
}
