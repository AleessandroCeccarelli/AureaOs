// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn delta(x: f64, y: f64) -> MouseMotionDelta {
    MouseMotionDelta { x, y }
}

#[test]
fn detects_deliberate_alternating_shake_once() {
    let mut detector = MouseShakeDetector::default();
    let mut detected = false;
    for (time, x) in [(0, 70.0), (60, -70.0), (120, 70.0), (180, -70.0)] {
        detected |= detector.update(delta(x, 0.0), time);
    }
    assert!(detected);
    assert!(!detector.update(delta(1.0, 0.0), 190));
}

#[test]
fn ignores_one_direction_and_axis_changes() {
    let mut detector = MouseShakeDetector::default();
    for (time, x) in [(0, 60.0), (50, 60.0), (100, 60.0), (150, 60.0)] {
        assert!(!detector.update(delta(x, 0.0), time));
    }
    let mut detector = MouseShakeDetector::default();
    for (time, x, y) in [
        (0, 70.0, 0.0),
        (60, 0.0, -70.0),
        (120, -70.0, 0.0),
        (180, 0.0, 70.0),
        (240, 70.0, 0.0),
        (300, 0.0, -70.0),
    ] {
        assert!(!detector.update(delta(x, y), time));
    }
}

#[test]
fn detects_across_timestamp_wraparound() {
    let mut detector = MouseShakeDetector::default();
    let start = u32::MAX - 100;
    for (offset, x) in [(0, 70.0), (60, -70.0), (120, 70.0), (180, -70.0)] {
        assert_eq!(
            detector.update(delta(x, 0.0), start.wrapping_add(offset)),
            offset == 180
        );
    }
}

#[test]
fn histories_are_isolated_and_removed_per_device() {
    let mut manager = MouseShakeManager::default();
    let first = InputDeviceId(1);
    let second = InputDeviceId(2);
    for (time, a, b) in [
        (0, 70.0, -70.0),
        (60, 70.0, -70.0),
        (120, 70.0, -70.0),
        (180, 70.0, -70.0),
    ] {
        assert!(!manager.update(first, delta(a, 0.0), time));
        assert!(!manager.update(second, delta(b, 0.0), time));
    }
    assert!(manager.remove(first));
    assert!(!manager.remove(first));
}

#[test]
fn ignores_non_finite_motion_and_resets_history() {
    let mut detector = MouseShakeDetector::default();
    assert!(!detector.update(delta(f64::NAN, 0.0), 0));
    assert!(!detector.update(delta(70.0, 0.0), 10));
}
