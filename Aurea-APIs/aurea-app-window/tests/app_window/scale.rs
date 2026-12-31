// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_app_window::ScaleTracker;

#[test]
fn the_default_scale_is_one() {
    assert_eq!(ScaleTracker::default().current(), 1);
}

#[test]
fn a_fractional_scale_is_rounded_up() {
    let mut scale = ScaleTracker::default();
    scale.set_fractional(150);
    assert_eq!(scale.current(), 2);
    scale.set_fractional(120);
    assert_eq!(scale.current(), 1);
    scale.set_fractional(121);
    assert_eq!(scale.current(), 2);
}

#[test]
fn the_compositors_integer_scale_wins_over_outputs() {
    let mut scale = ScaleTracker::default();
    scale.set_output_scale(1, 3);
    scale.enter(1);
    assert_eq!(scale.current(), 3);
    scale.set_preferred(2);
    assert_eq!(scale.current(), 2);
}

#[test]
fn the_sharpest_output_the_window_touches_wins() {
    let mut scale = ScaleTracker::default();
    scale.set_output_scale(1, 1);
    scale.set_output_scale(2, 2);
    scale.enter(1);
    assert_eq!(scale.current(), 1);
    scale.enter(2);
    assert_eq!(scale.current(), 2);
    scale.leave(2);
    assert_eq!(scale.current(), 1);
    scale.enter(2);
    scale.remove_output(2);
    assert_eq!(scale.current(), 1);
}

#[test]
fn nonsense_from_the_compositor_never_gives_less_than_one() {
    let mut scale = ScaleTracker::default();
    scale.set_preferred(0);
    scale.set_fractional(0);
    assert_eq!(scale.current(), 1);
}
