// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use aurea_desktop_api::input::PointerAccelerationProfile;

fn settings(speed: f64, natural: bool) -> PointerSettings {
    PointerSettings::new(PointerAccelerationProfile::Adaptive, 0.0, false)
        .unwrap()
        .with_scroll(speed, natural)
        .unwrap()
}

fn sample() -> MouseScrollInput {
    MouseScrollInput {
        horizontal: Some(2.0),
        vertical: Some(-3.0),
        horizontal_v120: Some(60.0),
        vertical_v120: Some(-240.0),
        horizontal_direction: MouseScrollDirection::Identical,
        vertical_direction: MouseScrollDirection::Inverted,
    }
}

#[test]
fn scales_axes_and_high_resolution_values() {
    let output = MouseScrollManager::apply(settings(2.0, false), sample());
    assert_eq!(output.horizontal, Some(4.0));
    assert_eq!(output.vertical, Some(-6.0));
    assert_eq!(output.horizontal_v120, Some(120.0));
    assert_eq!(output.vertical_v120, Some(-480.0));
    assert_eq!(output.horizontal_direction, MouseScrollDirection::Identical);
    assert_eq!(output.vertical_direction, MouseScrollDirection::Inverted);
}

#[test]
fn natural_scrolling_inverts_values_and_direction_metadata() {
    let output = MouseScrollManager::apply(settings(1.5, true), sample());
    assert_eq!(output.horizontal, Some(-3.0));
    assert_eq!(output.vertical, Some(4.5));
    assert_eq!(output.horizontal_v120, Some(-90.0));
    assert_eq!(output.vertical_v120, Some(360.0));
    assert_eq!(output.horizontal_direction, MouseScrollDirection::Inverted);
    assert_eq!(output.vertical_direction, MouseScrollDirection::Identical);
}

#[test]
fn preserves_nonzero_high_resolution_detents_after_rounding() {
    let input = MouseScrollInput {
        horizontal: None,
        vertical: None,
        horizontal_v120: Some(1.0),
        vertical_v120: Some(-1.0),
        horizontal_direction: MouseScrollDirection::Identical,
        vertical_direction: MouseScrollDirection::Identical,
    };
    let output = MouseScrollManager::apply(settings(0.25, false), input);
    assert_eq!(output.horizontal, None);
    assert_eq!(output.horizontal_v120, Some(1.0));
    assert_eq!(output.vertical_v120, Some(-1.0));
}

#[test]
fn preserves_absent_axes_and_zero_samples() {
    let input = MouseScrollInput {
        horizontal: None,
        vertical: Some(0.0),
        horizontal_v120: None,
        vertical_v120: Some(0.0),
        horizontal_direction: MouseScrollDirection::Inverted,
        vertical_direction: MouseScrollDirection::Identical,
    };
    let output = MouseScrollManager::apply(settings(3.0, false), input);
    assert_eq!(output.horizontal, None);
    assert_eq!(output.vertical, Some(0.0));
    assert_eq!(output.horizontal_v120, None);
    assert_eq!(output.vertical_v120, Some(0.0));
    assert_eq!(output.horizontal_direction, MouseScrollDirection::Inverted);
}
