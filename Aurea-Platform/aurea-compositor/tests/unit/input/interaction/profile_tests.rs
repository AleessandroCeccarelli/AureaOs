// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/interaction/profile.rs.
use super::{GestureProfile, PointingGesture, PointingInteraction, resolve_gesture_profile};

#[test]
fn four_finger_horizontal_swipes_resolve_workspace_navigation() {
    let profile = GestureProfile::default();
    assert_eq!(
        resolve_gesture_profile(
            &profile,
            PointingGesture::Swipe {
                fingers: 4,
                delta_x: -60.0,
                delta_y: 2.0,
            }
        ),
        Some(PointingInteraction::NextWorkspace)
    );
    assert_eq!(
        resolve_gesture_profile(
            &profile,
            PointingGesture::Swipe {
                fingers: 4,
                delta_x: 60.0,
                delta_y: 2.0,
            }
        ),
        Some(PointingInteraction::PreviousWorkspace)
    );
}

#[test]
fn three_finger_horizontal_swipes_switch_applications_not_workspaces() {
    let profile = GestureProfile::default();
    assert_ne!(
        resolve_gesture_profile(
            &profile,
            PointingGesture::Swipe {
                fingers: 3,
                delta_x: -80.0,
                delta_y: 2.0,
            }
        ),
        Some(PointingInteraction::NextWorkspace)
    );
    assert_eq!(
        resolve_gesture_profile(
            &profile,
            PointingGesture::Swipe {
                fingers: 3,
                delta_x: 80.0,
                delta_y: 1.0,
            }
        ),
        Some(PointingInteraction::PreviousApplication)
    );
}

#[test]
fn three_finger_up_swipe_opens_overview() {
    let profile = GestureProfile::default();
    assert_eq!(
        resolve_gesture_profile(
            &profile,
            PointingGesture::Swipe {
                fingers: 3,
                delta_x: 2.0,
                delta_y: -64.0,
            }
        ),
        Some(PointingInteraction::Overview)
    );
}

#[test]
fn three_finger_down_swipe_shows_desktop() {
    let profile = GestureProfile::default();
    assert_eq!(
        resolve_gesture_profile(
            &profile,
            PointingGesture::Swipe {
                fingers: 3,
                delta_x: 1.0,
                delta_y: 72.0,
            }
        ),
        Some(PointingInteraction::ShowDesktop)
    );
}

#[test]
fn three_finger_horizontal_swipe_switches_applications() {
    let profile = GestureProfile::default();
    assert_eq!(
        resolve_gesture_profile(
            &profile,
            PointingGesture::Swipe {
                fingers: 3,
                delta_x: -72.0,
                delta_y: 1.0,
            }
        ),
        Some(PointingInteraction::NextApplication)
    );
    assert_eq!(
        resolve_gesture_profile(
            &profile,
            PointingGesture::Swipe {
                fingers: 3,
                delta_x: 72.0,
                delta_y: 1.0,
            }
        ),
        Some(PointingInteraction::PreviousApplication)
    );
}

#[test]
fn short_or_diagonal_downward_swipes_do_not_show_desktop() {
    let profile = GestureProfile::default();
    assert_eq!(
        resolve_gesture_profile(
            &profile,
            PointingGesture::Swipe {
                fingers: 3,
                delta_x: 0.0,
                delta_y: 20.0,
            }
        ),
        None
    );
    assert_ne!(
        resolve_gesture_profile(
            &profile,
            PointingGesture::Swipe {
                fingers: 3,
                delta_x: 80.0,
                delta_y: 60.0,
            }
        ),
        Some(PointingInteraction::ShowDesktop)
    );
}

#[test]
fn downward_or_short_vertical_swipes_do_not_open_overview() {
    let profile = GestureProfile::default();
    assert_ne!(
        resolve_gesture_profile(
            &profile,
            PointingGesture::Swipe {
                fingers: 3,
                delta_x: 0.0,
                delta_y: 64.0,
            }
        ),
        Some(PointingInteraction::Overview)
    );
    assert_eq!(
        resolve_gesture_profile(
            &profile,
            PointingGesture::Swipe {
                fingers: 3,
                delta_x: 0.0,
                delta_y: -20.0,
            }
        ),
        None
    );
}

#[test]
fn nonstandard_pinch_and_single_finger_hold_have_no_desktop_binding() {
    let profile = GestureProfile::default();
    assert_eq!(
        resolve_gesture_profile(
            &profile,
            PointingGesture::Pinch {
                fingers: 4,
                scale: 0.8,
                rotation: 0.0,
            }
        ),
        None
    );
    assert_eq!(
        resolve_gesture_profile(&profile, PointingGesture::Hold { fingers: 1 }),
        None
    );
}

#[test]
fn invalid_gesture_samples_are_ignored() {
    let profile = GestureProfile::default();
    assert_eq!(
        resolve_gesture_profile(
            &profile,
            PointingGesture::Swipe {
                fingers: 3,
                delta_x: f64::NAN,
                delta_y: 0.0,
            }
        ),
        None
    );
}

#[test]
fn default_profile_passes_validation() {
    assert_eq!(GestureProfile::default().validate(), Ok(()));
}

#[test]
fn profile_rejects_zero_or_unavailable_finger_counts() {
    let mut profile = GestureProfile {
        workspace_swipe_fingers: 0,
        ..GestureProfile::default()
    };
    assert_eq!(
        profile.validate(),
        Err(super::GestureProfileError::InvalidFingerCount)
    );

    profile.workspace_swipe_fingers = 6;
    assert_eq!(
        profile.validate(),
        Err(super::GestureProfileError::InvalidFingerCount)
    );
}

#[test]
fn profile_rejects_conflicting_horizontal_gesture_finger_counts() {
    let profile = GestureProfile {
        workspace_swipe_fingers: 3,
        application_swipe_fingers: 3,
        ..GestureProfile::default()
    };
    assert_eq!(
        profile.validate(),
        Err(super::GestureProfileError::ConflictingHorizontalFingerCount)
    );
}

#[test]
fn profile_rejects_non_finite_or_unreachable_distance_thresholds() {
    let mut profile = GestureProfile {
        horizontal_threshold: f64::NAN,
        ..GestureProfile::default()
    };
    assert_eq!(
        profile.validate(),
        Err(super::GestureProfileError::InvalidDistanceThreshold)
    );

    profile.horizontal_threshold = 501.0;
    assert_eq!(
        profile.validate(),
        Err(super::GestureProfileError::InvalidDistanceThreshold)
    );
}
