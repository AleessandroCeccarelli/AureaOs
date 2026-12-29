// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The pointer position.

use aurea_compositor::service::input_bridge::PointerPosition;

#[test]
fn the_first_area_centres_the_pointer() {
    let mut pointer = PointerPosition::default();
    pointer.set_area(1920, 1080);
    assert_eq!((pointer.x(), pointer.y()), (960.0, 540.0));
}

#[test]
fn the_pointer_cannot_leave_the_area() {
    let mut pointer = PointerPosition::default();
    pointer.set_area(100, 50);
    pointer.move_by(-500.0, -500.0);
    assert_eq!((pointer.x(), pointer.y()), (0.0, 0.0));
    pointer.move_by(500.0, 500.0);
    assert_eq!((pointer.x(), pointer.y()), (99.0, 49.0));
}

#[test]
fn without_an_area_the_pointer_stays_put() {
    let mut pointer = PointerPosition::default();
    pointer.move_by(10.0, 10.0);
    assert_eq!((pointer.x(), pointer.y()), (0.0, 0.0));
}

#[test]
fn a_smaller_area_pulls_the_pointer_back_in() {
    let mut pointer = PointerPosition::default();
    pointer.set_area(1000, 1000);
    pointer.move_by(400.0, 400.0);
    pointer.set_area(100, 100);
    assert_eq!((pointer.x(), pointer.y()), (99.0, 99.0));
}

#[test]
fn non_finite_motion_is_ignored() {
    let mut pointer = PointerPosition::default();
    pointer.set_area(100, 100);
    pointer.move_by(f64::NAN, 5.0);
    pointer.move_by(f64::INFINITY, 5.0);
    assert_eq!((pointer.x(), pointer.y()), (50.0, 50.0));
}
