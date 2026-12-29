// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The pointer position.

use aurea_compositor::service::input_bridge::{PointerArea, PointerPosition};

fn at(pointer: &PointerPosition) -> (f64, f64) {
    (pointer.x(), pointer.y())
}

#[test]
fn the_first_area_centres_the_pointer() {
    let mut pointer = PointerPosition::default();
    pointer.set_area(1920, 1080);
    assert_eq!(at(&pointer), (960.0, 540.0));
}

#[test]
fn the_pointer_cannot_leave_the_area() {
    let mut pointer = PointerPosition::default();
    pointer.set_area(100, 50);
    pointer.move_by(-500.0, -500.0);
    assert_eq!(at(&pointer), (0.0, 0.0));
    pointer.move_by(500.0, 500.0);
    assert_eq!(at(&pointer), (99.0, 49.0));
}

#[test]
fn without_an_area_the_pointer_stays_put() {
    let mut pointer = PointerPosition::default();
    pointer.move_by(10.0, 10.0);
    assert_eq!(at(&pointer), (0.0, 0.0));
}

#[test]
fn a_smaller_area_pulls_the_pointer_back_in() {
    let mut pointer = PointerPosition::default();
    pointer.set_area(1000, 1000);
    pointer.move_by(400.0, 400.0);
    pointer.set_area(100, 100);
    assert_eq!(at(&pointer), (99.0, 99.0));
}

#[test]
fn non_finite_motion_is_ignored() {
    let mut pointer = PointerPosition::default();
    pointer.set_area(100, 100);
    pointer.move_by(f64::NAN, 5.0);
    pointer.move_by(f64::INFINITY, 5.0);
    assert_eq!(at(&pointer), (50.0, 50.0));
}

/// A 1920x1080 display with a smaller 1280x720 one to its right, tops aligned.
fn two_displays() -> Vec<PointerArea> {
    vec![
        PointerArea::new(0, 0, 1920, 1080),
        PointerArea::new(1920, 0, 1280, 720),
    ]
}

#[test]
fn the_pointer_crosses_from_one_display_to_the_next() {
    let mut pointer = PointerPosition::default();
    pointer.set_areas(two_displays());
    pointer.move_by(960.0 + 100.0, -540.0 + 100.0);
    assert_eq!(at(&pointer), (2020.0, 100.0));
}

#[test]
fn the_pointer_does_not_enter_the_gap_below_a_smaller_display() {
    let mut pointer = PointerPosition::default();
    pointer.set_areas(two_displays());
    pointer.move_by(1500.0, 500.0);
    // (2460, 1040) is below the small display: it lands on its bottom edge.
    assert_eq!(at(&pointer), (2460.0, 719.0));
}

#[test]
fn displays_at_negative_positions_are_reachable() {
    let mut pointer = PointerPosition::default();
    pointer.set_areas(vec![
        PointerArea::new(-1280, 0, 1280, 720),
        PointerArea::new(0, 0, 1920, 1080),
    ]);
    pointer.move_by(-5000.0, 0.0);
    assert_eq!(at(&pointer), (-1280.0, 360.0));
}

#[test]
fn removing_the_display_under_the_pointer_moves_it_to_the_nearest() {
    let mut pointer = PointerPosition::default();
    pointer.set_areas(two_displays());
    pointer.move_by(1500.0, 0.0);
    pointer.set_areas(vec![PointerArea::new(0, 0, 1920, 1080)]);
    assert_eq!(at(&pointer), (1919.0, 540.0));
}

#[test]
fn empty_displays_are_ignored_and_no_displays_freeze_the_pointer() {
    let mut pointer = PointerPosition::default();
    pointer.set_areas(vec![PointerArea::new(0, 0, 0, 0)]);
    pointer.move_by(10.0, 10.0);
    assert_eq!(at(&pointer), (0.0, 0.0));
    assert!(pointer.areas().is_empty());
}
