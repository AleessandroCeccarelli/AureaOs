// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_windowing::{
    SnapEdge, WindowGeometry, WindowSize, WindowingService, WindowingServiceError,
};

#[test]
fn size_validation_and_snap_regions_handle_bounds_and_odd_dimensions() {
    assert!(WindowSize::validated(1, 1).is_some());
    assert!(WindowSize::validated(16_384, 16_384).is_some());
    assert!(WindowSize::validated(0, 10).is_none());
    assert!(WindowSize::validated(16_385, 10).is_none());

    let area = WindowGeometry::new(100, 50, 101, 81);
    assert_eq!(
        area.snap_region(SnapEdge::Left),
        Some(WindowGeometry::new(100, 50, 50, 81))
    );
    assert_eq!(
        area.snap_region(SnapEdge::Right),
        Some(WindowGeometry::new(150, 50, 51, 81))
    );
    assert_eq!(
        area.snap_region(SnapEdge::Top),
        Some(WindowGeometry::new(100, 50, 101, 40))
    );
    assert_eq!(
        area.snap_region(SnapEdge::Bottom),
        Some(WindowGeometry::new(100, 90, 101, 41))
    );
    assert_eq!(
        WindowGeometry::new(0, 0, 1, 10).snap_region(SnapEdge::Left),
        None
    );
}

#[test]
fn centering_and_snapping_update_only_valid_mapped_windows() {
    let mut service = WindowingService::new();
    let id = service
        .register_window(WindowGeometry::new(0, 0, 400, 300))
        .unwrap();
    let work_area = WindowGeometry::new(100, 50, 1001, 801);

    let centered = service.center_window_in_work_area(id, work_area).unwrap();
    assert_eq!(centered, WindowGeometry::new(400, 300, 400, 300));

    assert_eq!(
        service.snap_window(id, work_area, SnapEdge::Right),
        Err(WindowingServiceError::UnknownWindow)
    );
    service.map_window(id).unwrap();
    let snapped = service.snap_window(id, work_area, SnapEdge::Right).unwrap();
    assert_eq!(snapped, WindowGeometry::new(600, 50, 501, 801));
    assert!(service.window(id).unwrap().floating);
}

#[test]
fn relocation_plan_is_bounded_and_rejected_when_source_state_changes() {
    let mut service = WindowingService::new();
    let id = service
        .register_window(WindowGeometry::new(100, 100, 400, 300))
        .unwrap();
    service.map_window(id).unwrap();

    let source = WindowGeometry::new(0, 0, 1920, 1080);
    let destination = WindowGeometry::new(1920, 0, 1280, 720);
    let plan = service
        .plan_window_relocation(id, source, destination)
        .unwrap();
    assert!(plan.geometry.x >= destination.x);
    assert!(plan.geometry.y >= destination.y);
    assert!(
        plan.geometry.x + plan.geometry.size.width as i32
            <= destination.x + destination.size.width as i32
    );
    service.commit_window_relocation(plan).unwrap();

    let stale = service
        .plan_window_relocation(id, destination, source)
        .unwrap();
    service
        .commit_window_geometry(id, WindowGeometry::new(2000, 100, 400, 300))
        .unwrap();
    assert_eq!(
        service.commit_window_relocation(stale),
        Err(WindowingServiceError::UnknownWindow)
    );
    assert_eq!(
        service.window(id).unwrap().geometry,
        WindowGeometry::new(2000, 100, 400, 300)
    );
}
