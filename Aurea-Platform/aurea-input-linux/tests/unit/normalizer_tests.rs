// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input-linux
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

#[test]
fn hold_gesture_normalization_preserves_begin_and_cancelled_end() {
    use aurea_desktop_api::input::{InputGestureKind as Kind, InputGesturePhase as Phase};

    let begin = normalize_gesture_sample(GestureSample {
        kind: Kind::Hold,
        phase: Phase::Begin,
        timestamp: 100,
        fingers: 3,
        delta: None,
        scale: None,
        angle: None,
        cancelled: None,
    })
    .expect("valid hold begin must be retained");
    assert!(matches!(
        begin,
        AureaInputEvent::Gesture {
            kind: Kind::Hold,
            phase: Phase::Begin,
            fingers: 3,
            delta_x: None,
            delta_y: None,
            scale: None,
            angle_delta_degrees: None,
            cancelled: None,
            ..
        }
    ));

    let end = normalize_gesture_sample(GestureSample {
        kind: Kind::Hold,
        phase: Phase::End,
        timestamp: 120,
        fingers: 3,
        delta: None,
        scale: None,
        angle: None,
        cancelled: Some(true),
    })
    .expect("cancelled hold end must be retained");
    assert!(matches!(
        end,
        AureaInputEvent::Gesture {
            kind: Kind::Hold,
            phase: Phase::End,
            cancelled: Some(true),
            ..
        }
    ));
}

#[test]
fn hold_gesture_rejects_synthetic_updates_and_invalid_finger_counts() {
    use aurea_desktop_api::input::{InputGestureKind as Kind, InputGesturePhase as Phase};

    assert!(
        normalize_gesture_sample(GestureSample {
            kind: Kind::Hold,
            phase: Phase::Update,
            timestamp: 101,
            fingers: 3,
            delta: None,
            scale: None,
            angle: None,
            cancelled: None
        })
        .is_none()
    );
    assert!(
        normalize_gesture_sample(GestureSample {
            kind: Kind::Hold,
            phase: Phase::Begin,
            timestamp: 102,
            fingers: 0,
            delta: None,
            scale: None,
            angle: None,
            cancelled: None
        })
        .is_none()
    );
}

#[test]
fn gesture_finger_count_rejects_zero_and_negative_provider_values() {
    assert_eq!(positive_finger_count(-1), None);
    assert_eq!(positive_finger_count(0), None);
    assert_eq!(positive_finger_count(1), Some(1));
    assert_eq!(positive_finger_count(5_i32), Some(5));
    assert_eq!(positive_finger_count(5_u32), Some(5));
}

#[test]
fn normalized_unit_coordinates_reject_non_finite_values_and_clamp_edges() {
    assert_eq!(unit_coordinate(f64::NAN), None);
    assert_eq!(unit_coordinate(f64::INFINITY), None);
    assert_eq!(unit_coordinate(-0.25), Some(0.0));
    assert_eq!(unit_coordinate(1.25), Some(1.0));
    assert_eq!(unit_coordinate(0.375), Some(0.375));
}

#[test]
fn high_resolution_wheel_values_reject_non_finite_and_out_of_range_samples() {
    assert_eq!(finite_i32(f64::NAN), None);
    assert_eq!(finite_i32(f64::INFINITY), None);
    assert_eq!(finite_i32(i32::MAX as f64), None);
    assert_eq!(finite_i32(i32::MAX as f64 + 4096.0), None);
    assert_eq!(finite_i32(i32::MIN as f64 - 4096.0), None);
    assert_eq!(finite_i32(i32::MIN as f64), Some(i32::MIN));
    assert_eq!(finite_i32(2_147_483_520.0), Some(2_147_483_520));
    assert_eq!(finite_i32(119.6), Some(120));
    assert_eq!(finite_i32(-119.6), Some(-120));
}

#[test]
fn optional_numeric_samples_reject_non_finite_values() {
    assert_eq!(finite(f64::NAN), None);
    assert_eq!(finite(f64::NEG_INFINITY), None);
    assert_eq!(finite(12.5), Some(12.5));
}

#[test]
fn pointer_axis_rejects_empty_samples_but_keeps_one_valid_axis() {
    assert!(
        normalize_pointer_scroll_values(
            10,
            f64::NAN,
            f64::INFINITY,
            None,
            None,
            InputAxisSource::Finger,
        )
        .is_none()
    );

    let event = normalize_pointer_scroll_values(
        11,
        f64::NAN,
        -2.5,
        None,
        None,
        InputAxisSource::Finger,
    )
    .expect("one valid axis must be retained");
    match event {
        AureaInputEvent::PointerAxis { axis, .. } => {
            assert_eq!(axis.horizontal, None);
            assert_eq!(axis.vertical, Some(-2.5));
        }
        _ => panic!("expected pointer axis"),
    }
}

#[test]
fn pointer_axis_preserves_high_resolution_wheel_only_samples() {
    let event = normalize_pointer_scroll_values(
        12,
        f64::NAN,
        f64::INFINITY,
        Some(30),
        None,
        InputAxisSource::Wheel,
    )
    .expect("valid v120 data is sufficient for a scroll event");

    match event {
        AureaInputEvent::PointerAxis { axis, .. } => {
            assert_eq!(axis.horizontal, None);
            assert_eq!(axis.vertical, None);
            assert_eq!(axis.horizontal_v120, Some(30));
            assert_eq!(axis.vertical_v120, None);
        }
        _ => panic!("expected pointer axis"),
    }
}

#[test]
fn gesture_delta_components_must_both_be_finite() {
    let invalid = Some((2.0_f64, f64::INFINITY));
    assert!(
        invalid
            .and_then(|(x, y)| Some((finite(x)?, finite(y)?)))
            .is_none()
    );
    let valid = Some((2.0_f64, -3.0_f64));
    assert_eq!(
        valid.and_then(|(x, y)| Some((finite(x)?, finite(y)?))),
        Some((2.0, -3.0))
    );
}
