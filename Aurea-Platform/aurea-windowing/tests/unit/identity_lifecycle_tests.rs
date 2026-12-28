// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_windowing::{WindowGeometry, WindowState, WindowingService, WindowingServiceError};

fn geometry() -> WindowGeometry {
    WindowGeometry::new(40, 30, 800, 600)
}

#[test]
fn reservation_registration_and_invalid_geometry_are_transactional() {
    let mut service = WindowingService::new();
    let id = service.reserve_window_id().unwrap();

    assert_eq!(
        service.register_reserved_window(id, WindowGeometry::new(0, 0, 0, 600)),
        Err(WindowingServiceError::InvalidGeometry)
    );
    assert!(service.window(id).is_none());

    service.cancel_window_reservation(id).unwrap();
    assert_eq!(
        service.register_reserved_window(id, geometry()),
        Err(WindowingServiceError::UnknownReservation)
    );
}

#[test]
fn mapping_focus_minimize_restore_and_removal_preserve_lifecycle_invariants() {
    let mut service = WindowingService::new();
    let first = service.register_window(geometry()).unwrap();
    let second = service
        .register_window(WindowGeometry::new(100, 80, 640, 480))
        .unwrap();

    service.map_window(first).unwrap();
    assert_eq!(service.focused_window(), Some(first));
    let first_generation = service.focus_snapshot().generation;

    service.map_window(second).unwrap();
    assert_eq!(service.focused_window(), Some(first));
    service.focus(second).unwrap();
    assert_eq!(service.focused_window(), Some(second));
    assert!(service.focus_snapshot().generation > first_generation);

    service.unmap_window(second).unwrap();
    assert_eq!(service.focused_window(), Some(first));
    assert!(!service.window(second).unwrap().mapped);

    service.minimize_window(first).unwrap();
    assert_eq!(service.focused_window(), None);
    assert!(service.is_minimized(first));
    assert!(!service.window(first).unwrap().mapped);

    service.restore_window(first).unwrap();
    assert_eq!(service.focused_window(), Some(first));
    assert!(service.window(first).unwrap().mapped);
    assert_eq!(service.window(first).unwrap().state, WindowState::Normal);

    service
        .maximize_window_to_geometry(first, WindowGeometry::new(0, 0, 1920, 1080))
        .unwrap();
    assert!(service.is_maximized(first));
    assert_eq!(service.window(first).unwrap().state, WindowState::Maximized);
    service.restore_maximized_window(first).unwrap();
    assert!(!service.is_maximized(first));
    assert_eq!(service.window(first).unwrap().geometry, geometry());

    service.remove_window(first).unwrap();
    assert!(service.window(first).is_none());
    assert_eq!(service.focused_window(), None);
    assert_eq!(service.window(second).unwrap().mapped, false);
}

#[test]
fn focus_noop_does_not_advance_generation_and_unknown_windows_are_rejected() {
    let mut service = WindowingService::new();
    let id = service.register_window(geometry()).unwrap();
    service.map_window(id).unwrap();
    let generation = service.focus_snapshot().generation;

    service.focus(id).unwrap();
    assert_eq!(service.focus_snapshot().generation, generation);

    let unknown = aurea_windowing::WindowId::new(u64::MAX).unwrap();
    assert_eq!(
        service.map_window(unknown),
        Err(WindowingServiceError::UnknownWindow)
    );
}
