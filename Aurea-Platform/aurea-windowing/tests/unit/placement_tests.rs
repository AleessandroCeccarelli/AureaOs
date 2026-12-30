// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_windowing::{
    CASCADE_STEP, WindowGeometry, WindowId, WindowPlacementRequest, WindowingService,
};

/// A 1000x800 work area with its origin at (100, 50).
fn area() -> WindowGeometry {
    WindowGeometry::new(100, 50, 1000, 800)
}

fn request(app: &str, size: (u32, u32)) -> WindowPlacementRequest {
    WindowPlacementRequest {
        app_id: Some(app.to_owned()),
        size: Some(size),
        ..WindowPlacementRequest::default()
    }
}

fn open(service: &mut WindowingService) -> WindowId {
    let window = service
        .register_window(WindowGeometry::new(0, 0, 800, 600))
        .unwrap();
    service.map_window(window).unwrap();
    window
}

fn place(
    service: &mut WindowingService,
    request: WindowPlacementRequest,
) -> (WindowId, WindowGeometry) {
    let window = open(service);
    let geometry = service.place_window(window, request, area()).unwrap();
    (window, geometry)
}

fn corner(geometry: WindowGeometry) -> (i32, i32) {
    (geometry.x, geometry.y)
}

#[test]
fn the_first_window_is_centred_at_the_size_it_asked_for() {
    let mut service = WindowingService::new();
    let (window, geometry) = place(&mut service, request("terminal", (400, 300)));
    assert_eq!(geometry, WindowGeometry::new(400, 300, 400, 300));
    assert_eq!(service.window(window).unwrap().geometry, geometry);
}

#[test]
fn a_window_that_asks_for_nothing_takes_sixty_percent() {
    let mut service = WindowingService::new();
    let small = WindowGeometry::new(0, 0, 1600, 900);
    let window = open(&mut service);
    let geometry = service
        .place_window(window, WindowPlacementRequest::default(), small)
        .unwrap();
    assert_eq!(geometry, WindowGeometry::new(320, 180, 960, 540));
}

#[test]
fn the_default_size_is_capped_on_a_large_display() {
    let mut service = WindowingService::new();
    let large = WindowGeometry::new(0, 0, 3840, 2160);
    let window = open(&mut service);
    let geometry = service
        .place_window(window, WindowPlacementRequest::default(), large)
        .unwrap();
    assert_eq!((geometry.size.width, geometry.size.height), (1280, 800));
}

#[test]
fn a_zero_side_of_a_request_falls_back_to_the_default() {
    let mut service = WindowingService::new();
    let (_, geometry) = place(&mut service, request("files", (500, 0)));
    // 60% of 800 is 480.
    assert_eq!((geometry.size.width, geometry.size.height), (500, 480));
}

#[test]
fn the_clients_limits_apply() {
    let mut service = WindowingService::new();
    let (_, bigger) = place(
        &mut service,
        WindowPlacementRequest {
            size: Some((100, 100)),
            minimum_size: Some((300, 200)),
            ..WindowPlacementRequest::default()
        },
    );
    assert_eq!((bigger.size.width, bigger.size.height), (300, 200));

    let (_, smaller) = place(
        &mut service,
        WindowPlacementRequest {
            size: Some((900, 700)),
            maximum_size: Some((600, 0)),
            ..WindowPlacementRequest::default()
        },
    );
    assert_eq!((smaller.size.width, smaller.size.height), (600, 700));
}

#[test]
fn a_window_is_never_larger_than_the_work_area() {
    let mut service = WindowingService::new();
    let (_, geometry) = place(&mut service, request("big", (5000, 5000)));
    assert_eq!(geometry, WindowGeometry::new(100, 50, 1000, 800));

    let (_, geometry) = place(
        &mut service,
        WindowPlacementRequest {
            minimum_size: Some((4000, 4000)),
            ..WindowPlacementRequest::default()
        },
    );
    assert_eq!((geometry.size.width, geometry.size.height), (1000, 800));
}

#[test]
fn windows_of_one_application_cascade() {
    let mut service = WindowingService::new();
    let (_, first) = place(&mut service, request("terminal", (400, 300)));
    let (_, second) = place(&mut service, request("terminal", (400, 300)));
    let (_, third) = place(&mut service, request("terminal", (400, 300)));
    assert_eq!(corner(first), (400, 300));
    assert_eq!(corner(second), (400 + CASCADE_STEP, 300 + CASCADE_STEP));
    assert_eq!(
        corner(third),
        (400 + 2 * CASCADE_STEP, 300 + 2 * CASCADE_STEP)
    );
}

#[test]
fn the_cascade_starts_again_at_the_top_left_at_the_edge() {
    let mut service = WindowingService::new();
    // A 900x700 window is centred at (150, 100) and leaves room for two
    // offsets; the third would pass the right edge of the work area.
    let (_, first) = place(&mut service, request("editor", (900, 700)));
    let (_, second) = place(&mut service, request("editor", (900, 700)));
    assert_eq!(corner(first), (150, 100));
    assert_eq!(corner(second), (180, 130));
    let (_, third) = place(&mut service, request("editor", (900, 700)));
    let (_, fourth) = place(&mut service, request("editor", (900, 700)));
    assert_eq!(corner(third), (100, 50));
    assert_eq!(corner(fourth), (130, 80));
}

#[test]
fn another_application_starts_centred_again() {
    let mut service = WindowingService::new();
    place(&mut service, request("terminal", (400, 300)));
    let (_, files) = place(&mut service, request("files", (400, 300)));
    assert_eq!(corner(files), (400, 300));
}

#[test]
fn windows_without_an_app_id_share_one_cascade() {
    let mut service = WindowingService::new();
    let anonymous = WindowPlacementRequest {
        size: Some((400, 300)),
        ..WindowPlacementRequest::default()
    };
    let (_, first) = place(&mut service, anonymous.clone());
    let (_, second) = place(&mut service, anonymous);
    assert_eq!(
        corner(second),
        (
            corner(first).0 + CASCADE_STEP,
            corner(first).1 + CASCADE_STEP
        )
    );
}

#[test]
fn closing_every_window_of_an_application_resets_its_cascade() {
    let mut service = WindowingService::new();
    let (first, _) = place(&mut service, request("terminal", (400, 300)));
    let (second, _) = place(&mut service, request("terminal", (400, 300)));
    service.remove_window(first).unwrap();
    service.remove_window(second).unwrap();
    let (_, again) = place(&mut service, request("terminal", (400, 300)));
    assert_eq!(corner(again), (400, 300));
}

#[test]
fn closing_one_window_keeps_the_cascade_of_the_others() {
    let mut service = WindowingService::new();
    let (first, _) = place(&mut service, request("terminal", (400, 300)));
    place(&mut service, request("terminal", (400, 300)));
    service.remove_window(first).unwrap();
    let (_, third) = place(&mut service, request("terminal", (400, 300)));
    assert_eq!(
        corner(third),
        (400 + 2 * CASCADE_STEP, 300 + 2 * CASCADE_STEP)
    );
}

#[test]
fn a_dialog_is_centred_on_its_parent_and_stays_out_of_the_cascade() {
    let mut service = WindowingService::new();
    let (parent, parent_geometry) = place(&mut service, request("editor", (400, 300)));
    let (_, dialog) = place(
        &mut service,
        WindowPlacementRequest {
            app_id: Some("editor".to_owned()),
            parent: Some(parent),
            size: Some((200, 100)),
            ..WindowPlacementRequest::default()
        },
    );
    assert_eq!(
        corner(dialog),
        (parent_geometry.x + 100, parent_geometry.y + 100)
    );
    let (_, next) = place(&mut service, request("editor", (400, 300)));
    assert_eq!(corner(next), (400 + CASCADE_STEP, 300 + CASCADE_STEP));
}

#[test]
fn a_dialog_stays_inside_the_work_area() {
    let mut service = WindowingService::new();
    let parent = open(&mut service);
    service
        .commit_window_geometry(parent, WindowGeometry::new(900, 600, 200, 200))
        .unwrap();
    let dialog = open(&mut service);
    let geometry = service
        .place_window(
            dialog,
            WindowPlacementRequest {
                parent: Some(parent),
                size: Some((400, 300)),
                ..WindowPlacementRequest::default()
            },
            area(),
        )
        .unwrap();
    assert_eq!(corner(geometry), (700, 550));
}

#[test]
fn an_unknown_or_own_parent_is_ignored() {
    let mut service = WindowingService::new();
    let window = open(&mut service);
    let geometry = service
        .place_window(
            window,
            WindowPlacementRequest {
                parent: Some(window),
                size: Some((400, 300)),
                ..WindowPlacementRequest::default()
            },
            area(),
        )
        .unwrap();
    assert_eq!(corner(geometry), (400, 300));
}

#[test]
fn a_window_is_placed_only_once() {
    let mut service = WindowingService::new();
    let (window, first) = place(&mut service, request("terminal", (400, 300)));
    let again = service
        .place_window(window, request("terminal", (100, 100)), area())
        .unwrap();
    assert_eq!(again, first);
}

#[test]
fn placement_needs_a_known_window_and_a_valid_area() {
    let mut service = WindowingService::new();
    let window = open(&mut service);
    service.remove_window(window).unwrap();
    assert!(
        service
            .place_window(window, WindowPlacementRequest::default(), area())
            .is_err()
    );
    let live = open(&mut service);
    let empty = WindowGeometry::new(0, 0, 0, 0);
    assert!(
        service
            .place_window(live, WindowPlacementRequest::default(), empty)
            .is_err()
    );
}


#[test]
fn coordinate_overflow_is_rejected_without_consuming_cascade_state() {
    let mut service = WindowingService::new();
    let window = open(&mut service);
    let overflowing_area = WindowGeometry::new(i32::MAX - 100, 0, 1000, 800);

    assert_eq!(
        service.place_window(window, request("terminal", (400, 300)), overflowing_area),
        Err(aurea_windowing::WindowingServiceError::InvalidGeometry)
    );

    let geometry = service
        .place_window(window, request("terminal", (400, 300)), area())
        .unwrap();
    assert_eq!(corner(geometry), (400, 300));
}

#[test]
fn an_already_placed_window_keeps_its_geometry_when_the_new_area_is_invalid() {
    let mut service = WindowingService::new();
    let (window, first) = place(&mut service, request("terminal", (400, 300)));
    let invalid_area = WindowGeometry::new(0, 0, 0, 0);

    let again = service
        .place_window(window, request("terminal", (900, 700)), invalid_area)
        .unwrap();

    assert_eq!(again, first);
}
