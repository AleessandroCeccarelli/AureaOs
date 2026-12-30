// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Placement as the bridge applies it when a window becomes visible.

use aurea_compositor::service::window_bridge::{PlacementRequest, WindowBridge};
use aurea_windowing::{WindowGeometry, WindowId};

fn area() -> WindowGeometry {
    WindowGeometry::new(0, 0, 1000, 800)
}

fn request(app: &str) -> PlacementRequest<u32> {
    PlacementRequest {
        app_id: Some(app.to_owned()),
        size: Some((400, 300)),
        ..PlacementRequest::default()
    }
}

fn open(bridge: &mut WindowBridge<u32>, surface: u32, request: PlacementRequest<u32>) -> WindowId {
    let window = bridge.surface_created(surface).unwrap();
    assert!(bridge.surface_mapped_placed(&surface, request, Some(area())));
    window
}

fn geometry(bridge: &WindowBridge<u32>, window: WindowId) -> WindowGeometry {
    bridge.windowing().window(window).unwrap().geometry
}

#[test]
fn the_first_window_opens_centred_at_the_size_it_asked_for() {
    let mut bridge = WindowBridge::new();
    let window = open(&mut bridge, 1, request("terminal"));
    assert_eq!(
        geometry(&bridge, window),
        WindowGeometry::new(300, 250, 400, 300)
    );
}

#[test]
fn a_window_without_a_size_takes_sixty_percent() {
    let mut bridge = WindowBridge::new();
    let window = open(&mut bridge, 1, PlacementRequest::default());
    assert_eq!(
        geometry(&bridge, window),
        WindowGeometry::new(200, 160, 600, 480)
    );
}

#[test]
fn windows_of_one_application_cascade() {
    let mut bridge = WindowBridge::new();
    let first = open(&mut bridge, 1, request("terminal"));
    let second = open(&mut bridge, 2, request("terminal"));
    let third = open(&mut bridge, 3, request("terminal"));
    assert_eq!(
        (geometry(&bridge, first).x, geometry(&bridge, first).y),
        (300, 250)
    );
    assert_eq!(
        (geometry(&bridge, second).x, geometry(&bridge, second).y),
        (330, 280)
    );
    assert_eq!(
        (geometry(&bridge, third).x, geometry(&bridge, third).y),
        (360, 310)
    );
}

#[test]
fn another_application_starts_centred_again() {
    let mut bridge = WindowBridge::new();
    open(&mut bridge, 1, request("terminal"));
    let files = open(&mut bridge, 2, request("files"));
    assert_eq!(
        (geometry(&bridge, files).x, geometry(&bridge, files).y),
        (300, 250)
    );
}

#[test]
fn closing_every_window_of_an_application_resets_its_cascade() {
    let mut bridge = WindowBridge::new();
    open(&mut bridge, 1, request("terminal"));
    open(&mut bridge, 2, request("terminal"));
    bridge.surface_destroyed(&1);
    bridge.surface_destroyed(&2);
    let again = open(&mut bridge, 3, request("terminal"));
    assert_eq!(
        (geometry(&bridge, again).x, geometry(&bridge, again).y),
        (300, 250)
    );
}

#[test]
fn a_dialog_opens_centred_on_its_parent_and_does_not_join_the_cascade() {
    let mut bridge = WindowBridge::new();
    let parent = open(&mut bridge, 1, request("editor"));
    let dialog = open(
        &mut bridge,
        2,
        PlacementRequest {
            app_id: Some("editor".to_owned()),
            parent: Some(1),
            size: Some((200, 100)),
            ..PlacementRequest::default()
        },
    );
    let p = geometry(&bridge, parent);
    let d = geometry(&bridge, dialog);
    assert_eq!((d.x, d.y), (p.x + 100, p.y + 100));
    // The next ordinary window cascades from the parent, not from the dialog.
    let next = open(&mut bridge, 3, request("editor"));
    assert_eq!(
        (geometry(&bridge, next).x, geometry(&bridge, next).y),
        (330, 280)
    );
}

#[test]
fn a_parent_that_is_not_a_window_is_ignored() {
    let mut bridge = WindowBridge::new();
    let window = open(
        &mut bridge,
        1,
        PlacementRequest {
            parent: Some(99),
            size: Some((400, 300)),
            ..PlacementRequest::default()
        },
    );
    assert_eq!(
        geometry(&bridge, window),
        WindowGeometry::new(300, 250, 400, 300)
    );
}

#[test]
fn a_window_shown_again_keeps_where_it_was() {
    let mut bridge = WindowBridge::new();
    let window = open(&mut bridge, 1, request("terminal"));
    bridge.surface_unmapped(&1);
    assert!(bridge.surface_mapped_placed(&1, request("terminal"), Some(area())));
    assert_eq!(
        geometry(&bridge, window),
        WindowGeometry::new(300, 250, 400, 300)
    );
}

#[test]
fn without_a_work_area_the_window_keeps_its_placeholder() {
    let mut bridge = WindowBridge::new();
    let window = bridge.surface_created(1).unwrap();
    let before = geometry(&bridge, window);
    assert!(bridge.surface_mapped_placed(&1, request("terminal"), None));
    assert_eq!(geometry(&bridge, window), before);
}


#[test]
fn a_failed_placement_does_not_map_the_window() {
    let mut bridge = WindowBridge::new();
    let window = bridge.surface_created(1).unwrap();
    let overflowing_area = WindowGeometry::new(i32::MAX - 100, 0, 1000, 800);

    assert!(!bridge.surface_mapped_placed(
        &1,
        request("terminal"),
        Some(overflowing_area)
    ));
    assert!(!bridge.windowing().window(window).unwrap().mapped);

    assert!(bridge.surface_mapped_placed(&1, request("terminal"), Some(area())));
    assert!(bridge.windowing().window(window).unwrap().mapped);
}
