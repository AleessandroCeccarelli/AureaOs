// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/tablet_calibration.rs.
use super::*;

    const DEVICE: InputDeviceId = InputDeviceId(17);

    #[test]
    fn identity_preserves_coordinates() {
        assert_eq!(
            TabletCalibration::IDENTITY.apply(0.2, 0.7, 16.0 / 9.0),
            Some((0.2, 0.7))
        );
    }

    #[test]
    fn active_area_is_scaled_to_full_output() {
        let profile = TabletCalibration::new(
            [0.25, 0.2, 0.5, 0.6],
            TabletRotation::Deg0,
            TabletAspectMode::Stretch,
            1.0,
        )
        .unwrap();
        assert_eq!(profile.apply(0.5, 0.5, 1.0), Some((0.5, 0.5)));
        assert_eq!(profile.apply(0.25, 0.2, 1.0), Some((0.0, 0.0)));
    }

    #[test]
    fn all_rotations_are_applied_clockwise() {
        let cases = [
            (TabletRotation::Deg0, (0.2, 0.3)),
            (TabletRotation::Deg90, (0.7, 0.2)),
            (TabletRotation::Deg180, (0.8, 0.7)),
            (TabletRotation::Deg270, (0.3, 0.8)),
        ];
        for (rotation, expected) in cases {
            let profile = TabletCalibration::new(
                [0.0, 0.0, 1.0, 1.0],
                rotation,
                TabletAspectMode::Stretch,
                1.0,
            )
            .unwrap();
            assert_eq!(profile.apply(0.2, 0.3, 1.0), Some(expected));
        }
    }

    #[test]
    fn preserve_mode_crops_the_longer_device_axis() {
        let profile = TabletCalibration::new(
            [0.0, 0.0, 1.0, 1.0],
            TabletRotation::Deg0,
            TabletAspectMode::Preserve,
            2.0,
        )
        .unwrap();

        // A 2:1 tablet mapped to a 1:1 output uses the centered middle half.
        assert_eq!(profile.apply(0.0, 0.5, 1.0), Some((0.0, 0.5)));
        assert_eq!(profile.apply(0.25, 0.5, 1.0), Some((0.0, 0.5)));
        assert_eq!(profile.apply(0.5, 0.5, 1.0), Some((0.5, 0.5)));
        assert_eq!(profile.apply(0.75, 0.5, 1.0), Some((1.0, 0.5)));
    }

    #[test]
    fn rejects_invalid_areas_and_ratios() {
        assert_eq!(
            TabletCalibration::new(
                [0.8, 0.0, 0.4, 1.0],
                TabletRotation::Deg0,
                TabletAspectMode::Stretch,
                1.0
            ),
            Err(TabletCalibrationError::ActiveAreaOutOfBounds)
        );
        assert_eq!(
            TabletCalibration::new(
                [0.0, 0.0, 1.0, 1.0],
                TabletRotation::Deg0,
                TabletAspectMode::Stretch,
                0.0
            ),
            Err(TabletCalibrationError::InvalidDeviceAspectRatio)
        );
        assert_eq!(
            TabletCalibration::new(
                [f64::NAN, 0.0, 1.0, 1.0],
                TabletRotation::Deg0,
                TabletAspectMode::Stretch,
                1.0
            ),
            Err(TabletCalibrationError::NonFiniteValue)
        );
    }

    #[test]
    fn profiles_are_independent_and_removed_with_device() {
        let mut map = TabletCalibrationMap::default();
        let profile = TabletCalibration::new(
            [0.1, 0.1, 0.8, 0.8],
            TabletRotation::Deg180,
            TabletAspectMode::Preserve,
            1.5,
        )
        .unwrap();
        map.set(DEVICE, profile);
        assert_eq!(map.get(DEVICE), profile);
        assert!(map.remove_device(DEVICE));
        assert_eq!(map.get(DEVICE), TabletCalibration::IDENTITY);
    }

    #[test]
    fn rejects_non_finite_runtime_coordinates() {
        assert_eq!(TabletCalibration::IDENTITY.apply(f64::NAN, 0.0, 1.0), None);
        assert_eq!(
            TabletCalibration::IDENTITY.apply(0.0, 0.0, f64::INFINITY),
            None
        );
    }
