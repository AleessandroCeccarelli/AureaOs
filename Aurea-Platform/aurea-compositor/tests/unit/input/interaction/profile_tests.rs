// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/interaction/profile.rs.
use super::{GestureProfile, PointingGesture, PointingInteraction};

    #[test]
    fn horizontal_swipes_resolve_in_both_directions() {
        let profile = GestureProfile::default();
        assert_eq!(
            profile.resolve(PointingGesture::Swipe {
                fingers: 3,
                delta_x: -60.0,
                delta_y: 2.0,
            }),
            Some(PointingInteraction::NextWorkspace)
        );
        assert_eq!(
            profile.resolve(PointingGesture::Swipe {
                fingers: 3,
                delta_x: 60.0,
                delta_y: 2.0,
            }),
            Some(PointingInteraction::PreviousWorkspace)
        );
    }

    #[test]
    fn vertical_or_short_swipes_do_not_switch_workspaces() {
        let profile = GestureProfile::default();
        assert_ne!(
            profile.resolve(PointingGesture::Swipe {
                fingers: 3,
                delta_x: 10.0,
                delta_y: 80.0,
            }),
            Some(PointingInteraction::NextWorkspace)
        );
        assert_eq!(
            profile.resolve(PointingGesture::Swipe {
                fingers: 3,
                delta_x: 20.0,
                delta_y: 1.0,
            }),
            None
        );
    }

    #[test]
    fn three_finger_up_swipe_opens_overview() {
        let profile = GestureProfile::default();
        assert_eq!(
            profile.resolve(PointingGesture::Swipe {
                fingers: 3,
                delta_x: 2.0,
                delta_y: -64.0,
            }),
            Some(PointingInteraction::Overview)
        );
    }

    #[test]
    fn three_finger_down_swipe_opens_app_expose() {
        let profile = GestureProfile::default();
        assert_eq!(
            profile.resolve(PointingGesture::Swipe {
                fingers: 3,
                delta_x: 1.0,
                delta_y: 72.0,
            }),
            Some(PointingInteraction::AppExpose)
        );
    }

    #[test]
    fn short_or_diagonal_downward_swipes_do_not_open_app_expose() {
        let profile = GestureProfile::default();
        assert_eq!(
            profile.resolve(PointingGesture::Swipe {
                fingers: 3,
                delta_x: 0.0,
                delta_y: 20.0,
            }),
            None
        );
        assert_ne!(
            profile.resolve(PointingGesture::Swipe {
                fingers: 3,
                delta_x: 80.0,
                delta_y: 60.0,
            }),
            Some(PointingInteraction::AppExpose)
        );
    }

    #[test]
    fn downward_or_short_vertical_swipes_do_not_open_overview() {
        let profile = GestureProfile::default();
        assert_ne!(
            profile.resolve(PointingGesture::Swipe {
                fingers: 3,
                delta_x: 0.0,
                delta_y: 64.0,
            }),
            Some(PointingInteraction::Overview)
        );
        assert_eq!(
            profile.resolve(PointingGesture::Swipe {
                fingers: 3,
                delta_x: 0.0,
                delta_y: -20.0,
            }),
            None
        );
    }

    #[test]
    fn four_finger_pinch_and_single_finger_hold_have_defaults() {
        let profile = GestureProfile::default();
        assert_eq!(
            profile.resolve(PointingGesture::Pinch {
                fingers: 4,
                scale: 0.8,
                rotation: 0.0,
            }),
            Some(PointingInteraction::Overview)
        );
        assert_eq!(
            profile.resolve(PointingGesture::Hold { fingers: 1 }),
            Some(PointingInteraction::ContextMenu)
        );
    }

    #[test]
    fn invalid_gesture_samples_are_ignored() {
        let profile = GestureProfile::default();
        assert_eq!(
            profile.resolve(PointingGesture::Swipe {
                fingers: 3,
                delta_x: f64::NAN,
                delta_y: 0.0,
            }),
            None
        );
    }
