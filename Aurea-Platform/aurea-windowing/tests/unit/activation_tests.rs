// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_windowing::{
    WindowActivationOutcome, WindowGeometry, WindowingService, WindowingServiceError,
};

fn geometry() -> WindowGeometry {
    WindowGeometry::new(40, 30, 800, 600)
}

fn two_mapped_windows() -> (
    WindowingService,
    aurea_windowing::WindowId,
    aurea_windowing::WindowId,
) {
    let mut service = WindowingService::new();
    let first = service.register_window(geometry()).unwrap();
    let second = service.register_window(geometry()).unwrap();
    service.map_window(first).unwrap();
    service.map_window(second).unwrap();
    assert_eq!(service.focused_window(), Some(first));
    (service, first, second)
}

#[test]
fn a_trusted_request_focuses_and_raises_the_window() {
    let (mut service, first, second) = two_mapped_windows();
    assert_eq!(
        service.request_activation(second, true),
        Ok(WindowActivationOutcome::Focused {
            workspace_switched: false,
            restored: false
        })
    );
    assert_eq!(service.focused_window(), Some(second));
    assert_eq!(service.snapshot().last().unwrap().id, second);
    assert_ne!(service.focused_window(), Some(first));
}

#[test]
fn an_untrusted_request_never_steals_focus() {
    let (mut service, first, second) = two_mapped_windows();
    let generation = service.focus_snapshot().generation;
    assert_eq!(
        service.request_activation(second, false),
        Ok(WindowActivationOutcome::AttentionRequested)
    );
    assert_eq!(service.focused_window(), Some(first));
    assert_eq!(service.focus_snapshot().generation, generation);
    assert!(service.requests_attention(second));
    assert_eq!(service.windows_requesting_attention(), vec![second]);
}

#[test]
fn focusing_a_window_clears_its_attention_mark() {
    let (mut service, _first, second) = two_mapped_windows();
    service.request_activation(second, false).unwrap();
    service.focus(second).unwrap();
    assert!(!service.requests_attention(second));
}

#[test]
fn a_focused_window_does_not_ask_for_attention() {
    let (mut service, first, _second) = two_mapped_windows();
    assert_eq!(
        service.request_activation(first, false),
        Ok(WindowActivationOutcome::AlreadyFocused)
    );
    assert_eq!(
        service.request_activation(first, true),
        Ok(WindowActivationOutcome::AlreadyFocused)
    );
    assert!(!service.requests_attention(first));
}

#[test]
fn a_trusted_request_restores_a_minimized_window() {
    let (mut service, first, second) = two_mapped_windows();
    service.minimize_window(second).unwrap();
    assert_eq!(
        service.request_activation(second, true),
        Ok(WindowActivationOutcome::Focused {
            workspace_switched: false,
            restored: true
        })
    );
    assert!(!service.is_minimized(second));
    assert_eq!(service.focused_window(), Some(second));
    let _ = first;
}

#[test]
fn an_untrusted_request_leaves_a_minimized_window_minimized() {
    let (mut service, _first, second) = two_mapped_windows();
    service.minimize_window(second).unwrap();
    assert_eq!(
        service.request_activation(second, false),
        Ok(WindowActivationOutcome::AttentionRequested)
    );
    assert!(service.is_minimized(second));
}

#[test]
fn a_trusted_request_switches_to_the_windows_workspace() {
    let (mut service, first, second) = two_mapped_windows();
    let home = service.active_workspace();
    let other = service.create_workspace().unwrap();
    service.move_to_workspace(second, other).unwrap();
    service.switch_workspace(home).unwrap();
    assert_eq!(
        service.request_activation(second, true),
        Ok(WindowActivationOutcome::Focused {
            workspace_switched: true,
            restored: false
        })
    );
    assert_eq!(service.active_workspace(), other);
    assert_eq!(service.focused_window(), Some(second));
    let _ = first;
}

#[test]
fn an_untrusted_request_does_not_switch_workspace() {
    let (mut service, first, second) = two_mapped_windows();
    let home = service.active_workspace();
    let other = service.create_workspace().unwrap();
    service.move_to_workspace(second, other).unwrap();
    service.switch_workspace(home).unwrap();
    service.request_activation(second, false).unwrap();
    assert_eq!(service.active_workspace(), home);
    assert_eq!(service.focused_window(), Some(first));
}

#[test]
fn unknown_and_hidden_windows_cannot_be_activated() {
    let mut service = WindowingService::new();
    let hidden = service.register_window(geometry()).unwrap();
    assert_eq!(
        service.request_activation(hidden, true),
        Err(WindowingServiceError::UnknownWindow)
    );
    let (mut other, first, _) = two_mapped_windows();
    other.remove_window(first).unwrap();
    assert_eq!(
        other.request_activation(first, true),
        Err(WindowingServiceError::UnknownWindow)
    );
}

#[test]
fn removing_a_window_drops_its_attention_mark() {
    let (mut service, _first, second) = two_mapped_windows();
    service.request_activation(second, false).unwrap();
    service.remove_window(second).unwrap();
    assert!(service.windows_requesting_attention().is_empty());
}
