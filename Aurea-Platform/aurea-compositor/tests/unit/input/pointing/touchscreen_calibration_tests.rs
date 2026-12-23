// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/touchscreen_calibration.rs.
use super::*;
use aurea_desktop_api::input::InputDeviceId;

const FIRST: InputDeviceId = InputDeviceId(11);
const SECOND: InputDeviceId = InputDeviceId(22);

#[test]
fn identity_profile_preserves_normalized_coordinates() {
    assert_eq!(
        TouchscreenCalibration::IDENTITY.apply(0.25, 0.75),
        Some((0.25, 0.75))
    );
}

#[test]
fn affine_profile_applies_scale_and_offset() {
    let calibration = TouchscreenCalibration::new([0.5, 0.0, 0.1, 0.0, 0.5, 0.2]).unwrap();

    let (mapped_x, mapped_y) = calibration.apply(0.4, 0.6).unwrap();
    assert!((mapped_x - 0.3).abs() < 1.0e-12);
    assert!((mapped_y - 0.5).abs() < 1.0e-12);
}

#[test]
fn affine_profile_can_correct_axis_inversion() {
    let calibration = TouchscreenCalibration::new([-1.0, 0.0, 1.0, 0.0, 1.0, 0.0]).unwrap();

    assert_eq!(calibration.apply(0.2, 0.7), Some((0.8, 0.7)));
}

#[test]
fn mapped_coordinates_are_clamped_to_panel_bounds() {
    let calibration = TouchscreenCalibration::new([1.0, 0.0, 0.4, 0.0, 1.0, -0.3]).unwrap();

    assert_eq!(calibration.apply(0.9, 0.1), Some((1.0, 0.0)));
}

#[test]
fn rejects_non_finite_coefficients() {
    assert_eq!(
        TouchscreenCalibration::new([1.0, 0.0, f64::NAN, 0.0, 1.0, 0.0]),
        Err(TouchscreenCalibrationError::NonFiniteCoefficient)
    );
}

#[test]
fn rejects_singular_transform() {
    assert_eq!(
        TouchscreenCalibration::new([1.0, 2.0, 0.0, 2.0, 4.0, 0.0]),
        Err(TouchscreenCalibrationError::SingularTransform)
    );
}

#[test]
fn rejects_non_finite_input_and_overflow() {
    let identity = TouchscreenCalibration::IDENTITY;
    assert_eq!(identity.apply(f64::INFINITY, 0.0), None);

    let large = TouchscreenCalibration::new([1.0e308, 0.0, 0.0, 0.0, 1.0, 0.0]).unwrap();
    assert_eq!(large.apply(2.0, 0.5), None);
}

#[test]
fn profiles_are_independent_and_default_to_identity() {
    let mut profiles = TouchscreenCalibrationMap::default();
    let offset = TouchscreenCalibration::new([1.0, 0.0, 0.1, 0.0, 1.0, 0.0]).unwrap();

    profiles.set(FIRST, offset);
    assert_eq!(profiles.get(FIRST), offset);
    assert_eq!(profiles.get(SECOND), TouchscreenCalibration::IDENTITY);
}

#[test]
fn disconnect_removes_only_the_matching_profile() {
    let mut profiles = TouchscreenCalibrationMap::default();
    profiles.set(FIRST, TouchscreenCalibration::IDENTITY);
    profiles.set(
        SECOND,
        TouchscreenCalibration::new([1.0, 0.0, 0.1, 0.0, 1.0, 0.0]).unwrap(),
    );

    assert!(profiles.remove_device(FIRST));
    assert!(!profiles.remove_device(FIRST));
    assert_eq!(
        profiles.get(SECOND).coefficients(),
        [1.0, 0.0, 0.1, 0.0, 1.0, 0.0]
    );
}


#[test]
fn least_squares_fit_recovers_affine_transform_from_five_targets() {
    // Measured points map to target points through:
    // tx = 0.9*x + 0.05*y + 0.02
    // ty = 0.04*x + 0.92*y + 0.02
    let samples = [
        (0.0, 0.0, 0.02, 0.02),
        (1.0, 0.0, 0.92, 0.06),
        (0.0, 1.0, 0.07, 0.94),
        (1.0, 1.0, 0.97, 0.98),
        (0.5, 0.5, 0.495, 0.50),
    ];
    let calibration = TouchscreenCalibration::fit_from_samples(&samples).unwrap();

    let (x, y) = calibration.apply(0.25, 0.75).unwrap();
    assert!((x - 0.2825).abs() < 1.0e-9);
    assert!((y - 0.72).abs() < 1.0e-9);
}

#[test]
fn affine_fit_rejects_too_few_targets() {
    assert_eq!(
        TouchscreenCalibration::fit_from_samples(&[
            (0.0, 0.0, 0.0, 0.0),
            (1.0, 0.0, 1.0, 0.0),
        ]),
        Err(TouchscreenCalibrationError::InsufficientSamples)
    );
}

#[test]
fn affine_fit_rejects_collinear_measurements() {
    assert_eq!(
        TouchscreenCalibration::fit_from_samples(&[
            (0.0, 0.0, 0.0, 0.0),
            (0.5, 0.5, 0.5, 0.5),
            (1.0, 1.0, 1.0, 1.0),
        ]),
        Err(TouchscreenCalibrationError::SingularTransform)
    );
}

#[test]
fn affine_fit_rejects_out_of_range_or_non_finite_samples() {
    assert_eq!(
        TouchscreenCalibration::fit_from_samples(&[
            (0.0, 0.0, 0.0, 0.0),
            (1.0, 0.0, 1.0, 0.0),
            (0.0, f64::NAN, 0.0, 1.0),
        ]),
        Err(TouchscreenCalibrationError::InvalidSample)
    );
}
