// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/tiling/drag/gesture.rs.
use super::*;

    #[test]
    fn gesture_stays_pending_until_threshold_is_crossed() {
        let mut gesture = MoveGesture::begin((100.0, 100.0), 6.0).unwrap();
        assert!(!gesture.update((103.0, 102.0)));
        assert_eq!(gesture.state(), MoveGestureState::Pending);
        assert!(gesture.update((106.0, 100.0)));
        assert_eq!(
            gesture.state(),
            MoveGestureState::Active {
                pointer: (106.0, 100.0)
            }
        );
    }

    #[test]
    fn active_gesture_does_not_fall_back_to_pending() {
        let mut gesture = MoveGesture::begin((0.0, 0.0), 4.0).unwrap();
        assert!(gesture.update((5.0, 0.0)));
        assert!(gesture.update((1.0, 1.0)));
        assert!(gesture.is_active());
    }

    #[test]
    fn finish_reports_activation_and_rejects_later_motion() {
        let mut pending = MoveGesture::begin((0.0, 0.0), 4.0).unwrap();
        assert!(!pending.finish());
        assert!(!pending.update((20.0, 20.0)));

        let mut active = MoveGesture::begin((0.0, 0.0), 4.0).unwrap();
        assert!(active.update((4.0, 0.0)));
        assert!(active.finish());
        assert_eq!(active.state(), MoveGestureState::Finished);
        assert!(!active.update((8.0, 0.0)));
    }

    #[test]
    fn invalid_pointer_samples_are_rejected_without_state_change() {
        let mut gesture = MoveGesture::begin((10.0, 10.0), 4.0).unwrap();
        assert!(!gesture.update((f64::NAN, 10.0)));
        assert_eq!(gesture.state(), MoveGestureState::Pending);
        assert_eq!(gesture.current_pointer(), (10.0, 10.0));
    }

    #[test]
    fn invalid_threshold_is_safely_treated_as_zero() {
        let mut gesture = MoveGesture::begin((0.0, 0.0), f64::NAN).unwrap();
        assert!(gesture.update((0.0, 0.0)));
    }
