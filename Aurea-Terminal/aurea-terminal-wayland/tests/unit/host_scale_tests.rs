// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

use super::ScaleTracker;

#[test]
fn defaults_to_one() {
    assert_eq!(ScaleTracker::default().current(), 1);
}

#[test]
fn preferred_buffer_scale_wins_over_outputs() {
    let mut tracker = ScaleTracker::default();
    tracker.set_output_scale(1, 3);
    tracker.enter(1);
    tracker.set_preferred(2);
    assert_eq!(tracker.current(), 2);
}

#[test]
fn highest_entered_output_scale_is_used_without_a_preference() {
    let mut tracker = ScaleTracker::default();
    tracker.set_output_scale(1, 1);
    tracker.set_output_scale(2, 2);
    tracker.set_output_scale(3, 4);
    tracker.enter(1);
    tracker.enter(2);
    assert_eq!(tracker.current(), 2);
    tracker.leave(2);
    assert_eq!(tracker.current(), 1);
}

#[test]
fn a_removed_output_no_longer_counts() {
    let mut tracker = ScaleTracker::default();
    tracker.set_output_scale(7, 3);
    tracker.enter(7);
    assert_eq!(tracker.current(), 3);
    tracker.remove_output(7);
    assert_eq!(tracker.current(), 1);
}

#[test]
fn nonsense_factors_never_drop_below_one() {
    let mut tracker = ScaleTracker::default();
    tracker.set_preferred(0);
    assert_eq!(tracker.current(), 1);
    tracker.set_output_scale(1, -2);
    tracker.enter(1);
    assert_eq!(tracker.current(), 1);
}

#[test]
fn a_fractional_scale_is_rendered_at_the_next_whole_number() {
    let mut tracker = ScaleTracker::default();
    tracker.set_fractional(150); // 1.25
    assert_eq!(tracker.current(), 2);
    tracker.set_fractional(120); // exactly 1
    assert_eq!(tracker.current(), 1);
    tracker.set_fractional(180); // 1.5
    assert_eq!(tracker.current(), 2);
    tracker.set_fractional(240); // exactly 2
    assert_eq!(tracker.current(), 2);
    tracker.set_fractional(300); // 2.5
    assert_eq!(tracker.current(), 3);
}

#[test]
fn the_fractional_scale_wins_over_integer_hints() {
    let mut tracker = ScaleTracker::default();
    tracker.set_preferred(1);
    tracker.set_output_scale(1, 1);
    tracker.enter(1);
    tracker.set_fractional(210); // 1.75
    assert_eq!(tracker.current(), 2);
}

#[test]
fn a_zero_fractional_scale_is_ignored() {
    let mut tracker = ScaleTracker::default();
    tracker.set_preferred(3);
    tracker.set_fractional(0);
    assert_eq!(tracker.current(), 3);
}
