// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_compositor::service::window_bridge::{
    MAX_BRIDGED_WINDOWS, WindowBridge, WindowBridgeError,
};

#[test]
fn a_created_surface_gets_a_window_that_is_not_yet_visible() {
    let mut bridge = WindowBridge::new();
    let window = bridge.surface_created(1_u32).unwrap();
    assert_eq!(bridge.window_of(&1), Some(window));
    assert_eq!(bridge.surface_of(window), Some(&1));
    assert!(!bridge.windowing().window(window).unwrap().mapped);
    assert_eq!(bridge.windowing().focused_window(), None);
}

#[test]
fn creating_the_same_surface_twice_gives_one_window() {
    let mut bridge = WindowBridge::new();
    let first = bridge.surface_created(1_u32).unwrap();
    assert_eq!(bridge.surface_created(1).unwrap(), first);
}

#[test]
fn mapping_shows_the_window_and_the_first_one_takes_focus() {
    let mut bridge = WindowBridge::new();
    let first = bridge.surface_created(1_u32).unwrap();
    let second = bridge.surface_created(2).unwrap();
    assert!(bridge.surface_mapped(&1));
    assert!(bridge.surface_mapped(&2));
    assert!(bridge.windowing().window(second).unwrap().mapped);
    assert_eq!(bridge.windowing().focused_window(), Some(first));
}

#[test]
fn unmapping_hides_the_window_and_moves_focus() {
    let mut bridge = WindowBridge::new();
    let first = bridge.surface_created(1_u32).unwrap();
    let second = bridge.surface_created(2).unwrap();
    bridge.surface_mapped(&1);
    bridge.surface_mapped(&2);
    assert!(bridge.surface_unmapped(&1));
    assert!(!bridge.windowing().window(first).unwrap().mapped);
    // Focus moves to the remaining mapped window.
    assert_eq!(bridge.windowing().focused_window(), Some(second));
}

#[test]
fn destroying_a_surface_removes_its_window() {
    let mut bridge = WindowBridge::new();
    let window = bridge.surface_created(1_u32).unwrap();
    bridge.surface_mapped(&1);
    assert!(bridge.surface_destroyed(&1));
    assert!(bridge.window_of(&1).is_none());
    assert!(bridge.windowing().window(window).is_none());
    assert_eq!(bridge.windowing().focused_window(), None);
}

#[test]
fn events_for_unknown_surfaces_are_ignored() {
    let mut bridge = WindowBridge::<u32>::new();
    assert!(!bridge.surface_mapped(&9));
    assert!(!bridge.surface_unmapped(&9));
    assert!(!bridge.surface_destroyed(&9));
}

#[test]
fn the_number_of_windows_is_bounded() {
    let mut bridge = WindowBridge::new();
    for surface in 0..MAX_BRIDGED_WINDOWS as u32 {
        bridge.surface_created(surface).unwrap();
    }
    assert_eq!(
        bridge.surface_created(u32::MAX),
        Err(WindowBridgeError::TooManyWindows)
    );
    // A destroyed window frees its place.
    bridge.surface_destroyed(&0);
    assert!(bridge.surface_created(u32::MAX).is_ok());
}
