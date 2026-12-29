// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! What each event does to the seat.

use aurea_compositor::service::{
    input_bridge::{InputRouter, RoutedInput, window_at},
    window_bridge::WindowBridge,
};
use aurea_desktop_api::input::{InputEvent, InputEventTimestampMicros};
use aurea_windowing::WindowGeometry;

use super::support::{Call, RecordingSeat, button, key, motion, scroll};

const LEFT: u32 = 0x110;

/// Two windows: surface 1 at (0,0) 800x600 and surface 2 moved to
/// (500,0) 400x600, above it. The pointer area is 1000x700, so the pointer
/// starts at (500,350): over both.
fn desktop() -> (WindowBridge<u32>, InputRouter, RecordingSeat) {
    let mut bridge = WindowBridge::new();
    for surface in [1_u32, 2] {
        bridge.surface_created(surface).unwrap();
        bridge.surface_mapped(&surface);
    }
    let second = bridge.window_of(&2).unwrap();
    bridge
        .windowing_mut()
        .maximize_window_to_geometry(second, WindowGeometry::new(500, 0, 400, 600))
        .unwrap();
    bridge.windowing_mut().focus(second).unwrap();
    let mut router = InputRouter::new();
    router.set_pointer_area(1000, 700);
    (bridge, router, RecordingSeat::default())
}

#[test]
fn the_topmost_window_is_the_one_hit() {
    let (bridge, _router, _seat) = desktop();
    let hit = window_at(&bridge, 600.0, 100.0).unwrap();
    assert_eq!(hit.surface, 2);
    assert_eq!((hit.local_x, hit.local_y), (100.0, 100.0));
    assert_eq!(window_at(&bridge, 100.0, 100.0).unwrap().surface, 1);
    assert!(window_at(&bridge, 950.0, 650.0).is_none());
}

#[test]
fn a_window_edge_belongs_to_the_window_only_inside() {
    let (bridge, _router, _seat) = desktop();
    assert!(window_at(&bridge, 899.0, 599.0).is_some());
    assert!(window_at(&bridge, 900.0, 300.0).is_none());
    assert!(window_at(&bridge, 799.0, 650.0).is_none());
    assert!(window_at(&bridge, 800.0, 650.0).is_none());
}

#[test]
fn a_minimized_window_is_never_hit() {
    let (mut bridge, _router, _seat) = desktop();
    let second = bridge.window_of(&2).unwrap();
    bridge.windowing_mut().minimize_window(second).unwrap();
    assert_eq!(window_at(&bridge, 600.0, 100.0).unwrap().surface, 1);
}

#[test]
fn moving_over_a_window_focuses_it_with_local_coordinates() {
    let (mut bridge, mut router, mut seat) = desktop();
    assert_eq!(
        router.route(&mut bridge, &mut seat, motion(10.0, -250.0)),
        RoutedInput::Delivered
    );
    // (510, 100): inside window 2 at local (10, 100).
    assert!(
        seat.calls
            .contains(&Call::PointerFocus(Some((2, 10.0, 100.0))))
    );
    assert!(seat.calls.contains(&Call::Motion(10.0, 100.0)));
}

#[test]
fn leaving_every_window_clears_the_pointer_focus() {
    let (mut bridge, mut router, mut seat) = desktop();
    router.route(&mut bridge, &mut seat, motion(450.0, 300.0));
    assert!(seat.calls.contains(&Call::PointerFocus(None)));
    assert!(
        !seat
            .calls
            .iter()
            .any(|call| matches!(call, Call::Motion(..)))
    );
}

#[test]
fn a_surface_the_seat_forgot_is_not_focused() {
    let (mut bridge, mut router, mut seat) = desktop();
    seat.dead.push(2);
    router.route(&mut bridge, &mut seat, motion(10.0, -250.0));
    assert!(seat.calls.contains(&Call::PointerFocus(None)));
    assert!(
        !seat
            .calls
            .iter()
            .any(|call| matches!(call, Call::Motion(..)))
    );
}

#[test]
fn a_click_focuses_the_window_before_the_client_sees_it() {
    let (mut bridge, mut router, mut seat) = desktop();
    // Window 2 has focus; click on window 1 where it is alone.
    router.route(&mut bridge, &mut seat, motion(-400.0, 0.0));
    seat.clear();
    router.route(&mut bridge, &mut seat, button(LEFT, true));

    let first = bridge.window_of(&1).unwrap();
    assert_eq!(bridge.windowing().focused_window(), Some(first));
    assert_eq!(seat.last_keyboard_focus(), Some(Some(1)));
    let focus_at = seat
        .calls
        .iter()
        .position(|call| *call == Call::KeyboardFocus(Some(1)))
        .unwrap();
    let button_at = seat
        .calls
        .iter()
        .position(|call| *call == Call::Button(LEFT, true))
        .unwrap();
    assert!(focus_at < button_at);
}

#[test]
fn releasing_a_button_does_not_move_the_focus() {
    let (mut bridge, mut router, mut seat) = desktop();
    router.route(&mut bridge, &mut seat, motion(-400.0, 0.0));
    let second = bridge.window_of(&2).unwrap();
    router.route(&mut bridge, &mut seat, button(LEFT, false));
    assert_eq!(bridge.windowing().focused_window(), Some(second));
    assert!(seat.calls.contains(&Call::Button(LEFT, false)));
}

#[test]
fn a_click_on_the_empty_desktop_keeps_the_focus() {
    let (mut bridge, mut router, mut seat) = desktop();
    router.route(&mut bridge, &mut seat, motion(450.0, 300.0));
    let second = bridge.window_of(&2).unwrap();
    router.route(&mut bridge, &mut seat, button(LEFT, true));
    assert_eq!(bridge.windowing().focused_window(), Some(second));
}

#[test]
fn keys_reach_the_seat_and_the_keyboard_follows_the_focused_window() {
    let (mut bridge, mut router, mut seat) = desktop();
    router.route(&mut bridge, &mut seat, key(30, true));
    assert_eq!(seat.last_keyboard_focus(), Some(Some(2)));
    assert!(seat.calls.contains(&Call::Key(30, true)));
}

#[test]
fn a_modifier_key_updates_the_modifiers_after_the_key() {
    let (mut bridge, mut router, mut seat) = desktop();
    router.route(&mut bridge, &mut seat, key(29, true));
    let key_at = seat
        .calls
        .iter()
        .position(|call| *call == Call::Key(29, true))
        .unwrap();
    let modifiers_at = seat
        .calls
        .iter()
        .position(|call| matches!(call, Call::Modifiers(m) if m.depressed == 0b100))
        .unwrap();
    assert!(key_at < modifiers_at);
}

#[test]
fn a_closed_focused_window_leaves_nobody_with_the_keyboard() {
    let (mut bridge, mut router, mut seat) = desktop();
    router.route(&mut bridge, &mut seat, key(30, true));
    bridge.surface_destroyed(&2);
    bridge.surface_destroyed(&1);
    seat.clear();
    router.sync_keyboard_focus(&bridge, &mut seat);
    assert_eq!(seat.last_keyboard_focus(), Some(None));
}

#[test]
fn a_focused_surface_the_seat_forgot_ends_with_no_keyboard_focus() {
    let (bridge, mut router, mut seat) = desktop();
    seat.dead.push(2);
    router.sync_keyboard_focus(&bridge, &mut seat);
    assert_eq!(seat.last_keyboard_focus(), Some(None));
}

#[test]
fn scrolling_sends_each_axis_that_has_a_value() {
    let (mut bridge, mut router, mut seat) = desktop();
    router.route(&mut bridge, &mut seat, scroll(Some(15.0), None));
    router.route(&mut bridge, &mut seat, scroll(None, Some(-3.0)));
    router.route(&mut bridge, &mut seat, scroll(Some(f64::NAN), None));
    let axes: Vec<_> = seat
        .calls
        .iter()
        .filter(|call| matches!(call, Call::Axis(..)))
        .collect();
    assert_eq!(
        axes,
        vec![&Call::Axis(true, 15.0), &Call::Axis(false, -3.0)]
    );
}

#[test]
fn touch_events_are_not_routed_yet() {
    let (mut bridge, mut router, mut seat) = desktop();
    let event = InputEvent::TouchUp {
        timestamp: InputEventTimestampMicros(1),
        slot: 0,
    };
    assert_eq!(
        router.route(&mut bridge, &mut seat, event),
        RoutedInput::Ignored
    );
    assert!(seat.calls.is_empty());
}
