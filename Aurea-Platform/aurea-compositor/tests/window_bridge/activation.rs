// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_compositor::service::window_bridge::WindowBridge;
use aurea_windowing::WindowActivationOutcome;

fn two_windows() -> WindowBridge<u32> {
    let mut bridge = WindowBridge::new();
    for surface in [1_u32, 2] {
        bridge.surface_created(surface).unwrap();
        bridge.surface_mapped(&surface);
    }
    bridge
}

#[test]
fn a_trusted_activation_focuses_the_surfaces_window() {
    let mut bridge = two_windows();
    let second = bridge.window_of(&2).unwrap();
    let outcome = bridge.activate(&2, true).unwrap().unwrap();
    assert!(matches!(outcome, WindowActivationOutcome::Focused { .. }));
    assert_eq!(bridge.windowing().focused_window(), Some(second));
}

#[test]
fn an_untrusted_activation_only_asks_for_attention() {
    let mut bridge = two_windows();
    let first = bridge.window_of(&1).unwrap();
    let second = bridge.window_of(&2).unwrap();
    let outcome = bridge.activate(&2, false).unwrap().unwrap();
    assert_eq!(outcome, WindowActivationOutcome::AttentionRequested);
    assert_eq!(bridge.windowing().focused_window(), Some(first));
    assert!(bridge.windowing().requests_attention(second));
}

#[test]
fn activating_an_unmanaged_surface_reports_none() {
    let mut bridge = two_windows();
    assert!(bridge.activate(&99, true).is_none());
}

#[test]
fn a_destroyed_window_can_no_longer_be_activated() {
    let mut bridge = two_windows();
    bridge.surface_destroyed(&2);
    assert!(bridge.activate(&2, true).is_none());
}
