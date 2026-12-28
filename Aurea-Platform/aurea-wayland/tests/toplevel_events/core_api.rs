// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::WaylandCoreState;

#[test]
fn a_new_state_has_no_toplevel_events() {
    let mut state = WaylandCoreState::default();
    assert!(state.take_toplevel_events().is_empty());
}
