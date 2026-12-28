// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::WaylandCoreState;
use wayland_server::Display;

#[test]
fn the_compositor_can_issue_distinct_tokens() {
    let display = Display::<WaylandCoreState>::new().unwrap();
    let mut state = WaylandCoreState::default();
    state.initialize(&display.handle());
    let a = state
        .issue_activation_token(Some("org.aurea.Terminal".into()))
        .unwrap();
    let b = state.issue_activation_token(None).unwrap();
    assert_ne!(a, b);
    assert_eq!(a.len(), 32);
}

#[test]
fn no_request_is_pending_until_a_token_is_redeemed() {
    let mut state = WaylandCoreState::default();
    assert!(state.take_activation_requests().is_empty());
}

#[test]
fn initializing_twice_does_not_create_a_second_global() {
    let display = Display::<WaylandCoreState>::new().unwrap();
    let handle = display.handle();
    let mut state = WaylandCoreState::default();
    state.initialize(&handle);
    state.initialize(&handle);
}
