// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointer_shake.rs.
use super::*;

    fn delta(x: f64, y: f64) -> Point<f64, Logical> {
        Point::from((x, y))
    }

    #[test]
    fn detects_deliberate_alternating_shake_once() {
        let mut detector = PointerShakeDetector::default();
        let mut detected = false;
        for (time, x) in [(0, 70.0), (60, -70.0), (120, 70.0), (180, -70.0)] {
            detected |= detector.update(delta(x, 0.0), time);
        }
        assert!(detected);
        assert!(!detector.update(delta(1.0, 0.0), 190));
    }

    #[test]
    fn does_not_detect_one_direction_motion() {
        let mut detector = PointerShakeDetector::default();
        for (time, x) in [(0, 60.0), (50, 60.0), (100, 60.0), (150, 60.0)] {
            assert!(!detector.update(delta(x, 0.0), time));
        }
    }

    #[test]
    fn does_not_treat_axis_changes_as_a_shake() {
        let mut detector = PointerShakeDetector::default();
        let motions = [
            (0, 70.0, 0.0),
            (60, 0.0, -70.0),
            (120, -70.0, 0.0),
            (180, 0.0, 70.0),
            (240, 70.0, 0.0),
            (300, 0.0, -70.0),
        ];

        for (time, x, y) in motions {
            assert!(!detector.update(delta(x, y), time));
        }
    }

    #[test]
    fn detects_shake_across_millisecond_counter_wraparound() {
        let mut detector = PointerShakeDetector::default();
        let start = u32::MAX - 100;

        for (offset, x) in [(0, 70.0), (60, -70.0), (120, 70.0), (180, -70.0)] {
            assert_eq!(
                detector.update(delta(x, 0.0), start.wrapping_add(offset)),
                offset == 180
            );
        }
    }

    #[test]
    fn interleaved_devices_cannot_combine_motion_into_a_false_shake() {
        let mut manager = PointerShakeManager::default();
        let first = InputDeviceId(1);
        let second = InputDeviceId(2);

        for (time, first_delta, second_delta) in [
            (0, 70.0, -70.0),
            (60, 70.0, -70.0),
            (120, 70.0, -70.0),
            (180, 70.0, -70.0),
        ] {
            assert!(!manager.update(first, delta(first_delta, 0.0), time));
            assert!(!manager.update(second, delta(second_delta, 0.0), time));
        }
    }

    #[test]
    fn removing_a_device_drops_only_its_shake_history() {
        let mut manager = PointerShakeManager::default();
        let first = InputDeviceId(3);
        let second = InputDeviceId(4);

        assert!(!manager.update(first, delta(70.0, 0.0), 0));
        assert!(!manager.update(second, delta(-70.0, 0.0), 0));
        assert!(manager.remove(first));
        assert!(!manager.remove(first));
        assert!(!manager.update(second, delta(-70.0, 0.0), 60));
    }

    #[test]
    fn ignores_non_finite_motion() {
        let mut detector = PointerShakeDetector::default();
        assert!(!detector.update(delta(f64::NAN, 0.0), 0));
        assert!(!detector.update(delta(70.0, 0.0), 10));
    }
