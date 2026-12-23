// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from touchscreen_calibration_session.rs.
use super::*;

const FIRST: InputDeviceId = InputDeviceId(101);
const SECOND: InputDeviceId = InputDeviceId(202);

#[test]
fn captures_five_targets_and_exposes_only_a_provisional_candidate() {
    let mut sessions = TouchscreenCalibrationSessions::default();
    sessions.begin(FIRST).unwrap();

    // The physical measurements match the five inset targets exactly.
    // Using screen corners (0.0/1.0) here would correctly produce a scale
    // and translation because the targets are intentionally inset by 8%.
    let measured = TOUCHSCREEN_CALIBRATION_TARGETS;
    for (index, point) in measured.into_iter().enumerate() {
        assert_eq!(
            sessions.next_target(FIRST).unwrap(),
            Some(TOUCHSCREEN_CALIBRATION_TARGETS[index])
        );
        let result = sessions.record(FIRST, point.0, point.1).unwrap();
        assert_eq!(result.is_some(), index == 4);
    }

    assert_eq!(sessions.next_target(FIRST).unwrap(), None);
    let candidate = sessions.candidate(FIRST).unwrap().unwrap();
    assert_eq!(candidate, TouchscreenCalibration::IDENTITY);
    assert_eq!(sessions.confirm(FIRST).unwrap(), candidate);
    assert_eq!(
        sessions.candidate(FIRST),
        Err(TouchscreenCalibrationSessionError::NotActive)
    );
}

#[test]
fn cancellation_discards_capture_without_affecting_other_devices() {
    let mut sessions = TouchscreenCalibrationSessions::default();
    sessions.begin(FIRST).unwrap();
    sessions.begin(SECOND).unwrap();
    sessions.record(FIRST, 0.1, 0.1).unwrap();

    assert!(sessions.cancel(FIRST));
    assert!(!sessions.cancel(FIRST));
    assert_eq!(
        sessions.next_target(SECOND).unwrap(),
        Some(TOUCHSCREEN_CALIBRATION_TARGETS[0])
    );
}

#[test]
fn rejects_duplicate_sessions_and_invalid_measurements() {
    let mut sessions = TouchscreenCalibrationSessions::default();
    sessions.begin(FIRST).unwrap();
    assert_eq!(
        sessions.begin(FIRST),
        Err(TouchscreenCalibrationSessionError::AlreadyActive)
    );
    assert_eq!(
        sessions.record(FIRST, f64::NAN, 0.5),
        Err(TouchscreenCalibrationSessionError::InvalidMeasurement)
    );
    assert_eq!(
        sessions.record(FIRST, 1.1, 0.5),
        Err(TouchscreenCalibrationSessionError::InvalidMeasurement)
    );
}

#[test]
fn confirmation_is_unavailable_until_all_targets_are_captured() {
    let mut sessions = TouchscreenCalibrationSessions::default();
    sessions.begin(FIRST).unwrap();
    assert_eq!(
        sessions.confirm(FIRST),
        Err(TouchscreenCalibrationSessionError::NotReady)
    );
    assert_eq!(
        sessions.record(InputDeviceId(999), 0.5, 0.5),
        Err(TouchscreenCalibrationSessionError::NotActive)
    );
}

#[test]
fn disconnected_device_session_can_be_removed_independently() {
    let mut sessions = TouchscreenCalibrationSessions::default();
    sessions.begin(FIRST).unwrap();
    sessions.begin(SECOND).unwrap();

    assert!(sessions.remove_device(FIRST));
    assert_eq!(
        sessions.next_target(SECOND).unwrap(),
        Some(TOUCHSCREEN_CALIBRATION_TARGETS[0])
    );
}
