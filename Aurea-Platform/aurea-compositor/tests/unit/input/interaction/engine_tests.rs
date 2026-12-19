// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/interaction/engine.rs.
use super::*;

#[test]
fn completed_four_finger_swipe_queues_workspace_action() {
    let mut engine = InteractionEngine::new();
    let device = InputDeviceId(1);
    engine.begin_swipe(device, 4);
    engine.update_swipe(device, -80.0, 2.0);
    engine.end_swipe(device, false);

    assert_eq!(
        engine.take_pending_interaction(),
        Some(PointingInteraction::NextWorkspace)
    );
    assert_eq!(engine.take_pending_interaction(), None);
}

#[test]
fn simultaneous_devices_keep_independent_swipe_sequences() {
    let mut engine = InteractionEngine::new();
    let first = InputDeviceId(1);
    let second = InputDeviceId(2);
    engine.begin_swipe(first, 4);
    engine.begin_swipe(second, 4);
    engine.update_swipe(first, -80.0, 0.0);
    engine.update_swipe(second, 80.0, 0.0);
    engine.end_swipe(first, false);
    engine.end_swipe(second, false);

    assert_eq!(
        engine.take_pending_interaction(),
        Some(PointingInteraction::NextWorkspace)
    );
    assert_eq!(
        engine.take_pending_interaction(),
        Some(PointingInteraction::PreviousWorkspace)
    );
}

#[test]
fn cancelled_swipe_does_not_queue_action() {
    let mut engine = InteractionEngine::new();
    let device = InputDeviceId(3);
    engine.begin_swipe(device, 4);
    engine.update_swipe(device, -100.0, 0.0);
    engine.end_swipe(device, true);

    assert_eq!(engine.take_pending_interaction(), None);
}

#[test]
fn ending_a_different_gesture_kind_does_not_discard_active_sequence() {
    let mut engine = InteractionEngine::new();
    let device = InputDeviceId(5);
    engine.begin_swipe(device, 4);
    engine.update_swipe(device, -80.0, 0.0);

    engine.end_pinch(device, false);
    engine.end_swipe(device, false);

    assert_eq!(
        engine.take_pending_interaction(),
        Some(PointingInteraction::NextWorkspace)
    );
}

#[test]
fn disconnect_removes_completed_but_not_yet_dispatched_actions() {
    let mut engine = InteractionEngine::new();
    let device = InputDeviceId(6);
    engine.begin_swipe(device, 4);
    engine.update_swipe(device, -80.0, 0.0);
    engine.end_swipe(device, false);

    engine.remove_device(device);

    assert_eq!(engine.take_pending_interaction(), None);
}

#[test]
fn disconnecting_one_device_preserves_other_device_actions() {
    let mut engine = InteractionEngine::new();
    let removed = InputDeviceId(7);
    let retained = InputDeviceId(8);

    engine.begin_swipe(removed, 4);
    engine.update_swipe(removed, -80.0, 0.0);
    engine.end_swipe(removed, false);
    engine.begin_swipe(retained, 4);
    engine.update_swipe(retained, 80.0, 0.0);
    engine.end_swipe(retained, false);

    engine.remove_device(removed);

    assert_eq!(
        engine.take_pending_interaction(),
        Some(PointingInteraction::PreviousWorkspace)
    );
    assert_eq!(engine.take_pending_interaction(), None);
}

#[test]
fn pending_interaction_queue_is_bounded() {
    let mut engine = InteractionEngine::new();
    let device = InputDeviceId(9);

    for _ in 0..(MAX_PENDING_INTERACTIONS + 1) {
        engine.begin_swipe(device, 4);
        engine.update_swipe(device, -80.0, 0.0);
        engine.end_swipe(device, false);
    }

    let mut received = 0;
    while engine.take_pending_interaction().is_some() {
        received += 1;
    }

    assert_eq!(received, MAX_PENDING_INTERACTIONS);
}

#[test]
fn unsupported_pinch_does_not_queue_a_desktop_action() {
    let mut engine = InteractionEngine::new();
    let device = InputDeviceId(4);
    engine.begin_pinch(device, 4);
    engine.update_pinch(device, 0.8, 0.0);
    engine.end_pinch(device, false);

    assert_eq!(
        engine.take_pending_interaction(),
        None
    );
}

#[test]
fn invalid_profile_update_preserves_last_known_good_policy() {
    let mut engine = InteractionEngine::new();
    let invalid = GestureProfile {
        horizontal_threshold: f64::NAN,
        ..GestureProfile::default()
    };

    assert_eq!(
        engine.set_profile(invalid),
        Err(GestureProfileError::InvalidDistanceThreshold)
    );
    assert_eq!(
        engine.resolve(PointingGesture::Swipe {
            fingers: 4,
            delta_x: -64.0,
            delta_y: 0.0,
        }),
        Some(PointingInteraction::NextWorkspace)
    );
}

#[test]
fn touchpads_can_keep_independent_gesture_profiles() {
    let mut engine = InteractionEngine::new();
    let default_device = InputDeviceId(20);
    let customized_device = InputDeviceId(21);
    let customized = GestureProfile {
        workspace_swipe_fingers: 4,
        ..GestureProfile::default()
    };
    engine
        .set_device_profile(customized_device, customized)
        .expect("valid device profile");

    let swipe = PointingGesture::Swipe {
        fingers: 3,
        delta_x: -80.0,
        delta_y: 0.0,
    };
    assert_eq!(
        engine.resolve_for(default_device, swipe),
        Some(PointingInteraction::NextApplication)
    );
    assert_eq!(
        engine.resolve_for(customized_device, swipe),
        Some(PointingInteraction::NextApplication)
    );
    assert_eq!(
        engine.resolve_for(
            customized_device,
            PointingGesture::Swipe {
                fingers: 4,
                delta_x: -80.0,
                delta_y: 0.0,
            }
        ),
        Some(PointingInteraction::NextWorkspace)
    );
}

#[test]
fn removing_touchpad_discards_its_custom_gesture_profile() {
    let mut engine = InteractionEngine::new();
    let device = InputDeviceId(22);
    let customized = GestureProfile {
        workspace_swipe_fingers: 4,
        ..GestureProfile::default()
    };
    engine
        .set_device_profile(device, customized)
        .expect("valid device profile");

    engine.remove_device(device);

    assert_eq!(
        engine.device_profile(device).workspace_swipe_fingers,
        GestureProfile::default().workspace_swipe_fingers
    );
}
