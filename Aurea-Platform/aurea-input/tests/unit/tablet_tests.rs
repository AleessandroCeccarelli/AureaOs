// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input
// Copyright (C) 2026 Alessandro Ceccarelli

#[test]
fn native_tool_sample_validates_coordinates_and_uses_pressure_policy() {
    let update = TabletInputManager::normalize_tool_sample(
        TabletToolSample {
            x: Some(0.25),
            y: Some(f64::NAN),
            axes: TabletAxisSample {
                pressure_changed: true,
                pressure: 0.75,
                tilt_changed: true,
                tilt_x: 12.0,
                tilt_y: -18.0,
                ..TabletAxisSample::default()
            },
        },
        None,
    );
    assert_eq!(update.position.x, Some(0.25));
    assert_eq!(update.position.y, None);
    assert_eq!(update.axes.pressure, Some(0.75));
    assert_eq!(update.axes.tilt, Some((12.0, -18.0)));
}

#[test]
fn native_tool_samples_persist_partial_axis_updates_until_proximity_ends() {
    let mut manager = TabletInputManager::default();
    let id = tool(77);
    manager.proximity_in(id);
    let first = manager.apply_native_sample(
        id,
        TabletToolSample {
            x: Some(0.2),
            y: Some(0.4),
            axes: TabletAxisSample {
                pressure_changed: true,
                pressure: 0.6,
                ..TabletAxisSample::default()
            },
        },
        None,
    );
    assert!(first.is_some());
    let second = manager.apply_native_sample(
        id,
        TabletToolSample {
            x: Some(0.3),
            axes: TabletAxisSample {
                tilt_changed: true,
                tilt_x: 10.0,
                tilt_y: -5.0,
                ..TabletAxisSample::default()
            },
            ..TabletToolSample::default()
        },
        None,
    );
    assert!(second.is_some());
    let current = manager.native_sample_state(id).unwrap();
    assert_eq!(current.position.x, Some(0.3));
    assert_eq!(current.position.y, Some(0.4));
    assert_eq!(current.axes.pressure, Some(0.6));
    assert_eq!(current.axes.tilt, Some((10.0, -5.0)));
    manager.proximity_out(id);
    assert_eq!(manager.native_sample_state(id), None);
}

#[test]
fn native_pen_active_source_is_exclusive_by_hardware_identity() {
    use aurea_desktop_api::input::InputTabletToolType;
    let mut manager = TabletInputManager::default();
    let first = tool(91);
    let second = TabletToolId {
        device: InputDeviceId(92),
        serial: 42,
        tool_id: 8,
    };
    let metadata = TabletToolMetadata {
        tool_type: InputTabletToolType::Pen,
        hardware_serial: 777,
        hardware_id_wacom: 888,
        has_pressure: true,
        has_tilt: true,
    };
    manager.register_native_tool(first, metadata);
    manager.register_native_tool(second, metadata);
    assert_eq!(manager.claim_active_source(first), None);
    assert_eq!(manager.claim_active_source(second), Some(first));
    assert!(!manager.owns_active_source(first));
    assert!(manager.owns_active_source(second));
    assert!(!manager.release_active_source(first));
    assert!(manager.release_active_source(second));
}

#[test]
fn native_tool_metadata_is_device_scoped_and_survives_proximity() {
    use aurea_desktop_api::input::InputTabletToolType;
    let mut manager = TabletInputManager::default();
    let id = tool(88);
    let metadata = TabletToolMetadata {
        tool_type: InputTabletToolType::Eraser,
        hardware_serial: 1234,
        hardware_id_wacom: 5678,
        has_pressure: true,
        has_tilt: false,
    };
    assert!(manager.register_native_tool(id, metadata));
    assert_eq!(manager.native_tool_metadata(id), Some(metadata));
    manager.proximity_in(id);
    manager.proximity_out(id);
    assert_eq!(manager.native_tool_metadata(id), Some(metadata));
    manager.remove_device(id.device);
    assert_eq!(manager.native_tool_metadata(id), None);
}

#[test]
fn axis_policy_preserves_change_flags_and_clamps_ranges() {
    let update = TabletInputManager::normalize_axes(
        TabletAxisSample {
            pressure_changed: true,
            pressure: 1.4,
            distance_changed: true,
            distance: -0.2,
            tilt_changed: true,
            tilt_x: 120.0,
            tilt_y: -120.0,
            rotation_changed: true,
            rotation_degrees: -90.0,
            slider_changed: true,
            slider: 2.0,
            wheel_changed: true,
            wheel_delta_degrees: 12.0,
            wheel_delta_discrete: 1.0,
        },
        None,
    );

    assert_eq!(update.pressure, Some(1.0));
    assert_eq!(update.distance, Some(0.0));
    assert_eq!(update.tilt, Some((90.0, -90.0)));
    assert_eq!(update.rotation_degrees, Some(270.0));
    assert_eq!(update.slider, Some(1.0));
    assert_eq!(update.wheel, Some((12.0, 1.0)));
}

#[test]
fn axis_policy_omits_unchanged_and_non_finite_axes() {
    let update = TabletInputManager::normalize_axes(
        TabletAxisSample {
            pressure_changed: false,
            pressure: f64::NAN,
            distance_changed: true,
            distance: f64::INFINITY,
            tilt_changed: true,
            tilt_x: 10.0,
            tilt_y: f64::NAN,
            rotation_changed: true,
            rotation_degrees: f64::NAN,
            slider_changed: true,
            slider: f64::INFINITY,
            wheel_changed: true,
            wheel_delta_degrees: 4.0,
            wheel_delta_discrete: f64::NAN,
        },
        None,
    );

    assert_eq!(update.pressure, None);
    assert_eq!(update.distance, None);
    assert_eq!(update.tilt, None);
    assert_eq!(update.rotation_degrees, None);
    assert_eq!(update.slider, None);
    assert_eq!(update.wheel, None);
}

use super::*;

fn tool(device: u64) -> TabletToolId {
    TabletToolId {
        device: InputDeviceId(device),
        serial: 42,
        tool_id: 7,
    }
}

#[test]
fn tablet_pad_axis_policy_preserves_termination_and_bounds() {
    use aurea_desktop_api::input::{InputTabletPadAxisSource, InputTabletPadEvent};
    let ring = TabletInputManager::normalize_pad_event(InputTabletPadEvent::Ring {
        timestamp: aurea_desktop_api::input::InputEventTimestampMicros(1),
        ring: 0,
        position_degrees: 450.0,
        source: InputTabletPadAxisSource::Finger,
        mode: 2,
    })
    .unwrap();
    assert!(
        matches!(ring, InputTabletPadEvent::Ring { position_degrees, .. } if position_degrees == 90.0)
    );

    let strip = TabletInputManager::normalize_pad_event(InputTabletPadEvent::Strip {
        timestamp: aurea_desktop_api::input::InputEventTimestampMicros(2),
        strip: 1,
        position: -1.0,
        source: InputTabletPadAxisSource::Finger,
        mode: 0,
    })
    .unwrap();
    assert!(matches!(strip, InputTabletPadEvent::Strip { position, .. } if position == -1.0));
}

#[test]
fn tablet_pad_policy_rejects_invalid_negative_axis_values() {
    use aurea_desktop_api::input::{InputTabletPadAxisSource, InputTabletPadEvent};
    let ring = InputTabletPadEvent::Ring {
        timestamp: aurea_desktop_api::input::InputEventTimestampMicros(1),
        ring: 0,
        position_degrees: -2.0,
        source: InputTabletPadAxisSource::Finger,
        mode: 0,
    };
    let strip = InputTabletPadEvent::Strip {
        timestamp: aurea_desktop_api::input::InputEventTimestampMicros(1),
        strip: 0,
        position: -0.5,
        source: InputTabletPadAxisSource::Finger,
        mode: 0,
    };
    assert!(TabletInputManager::normalize_pad_event(ring).is_none());
    assert!(TabletInputManager::normalize_pad_event(strip).is_none());
}

#[test]
fn tablet_pad_mode_change_clears_previous_control_state() {
    use aurea_desktop_api::input::{
        InputButtonState, InputEventTimestampMicros, InputTabletPadEvent as Event,
    };
    let mut manager = TabletPadManager::default();
    let id = InputDeviceId(12);
    let down = Event::Button {
        timestamp: InputEventTimestampMicros(1),
        button: 1,
        state: InputButtonState::Pressed,
        mode: 0,
    };
    let switched = Event::Button {
        timestamp: InputEventTimestampMicros(2),
        button: 2,
        state: InputButtonState::Pressed,
        mode: 1,
    };
    assert_eq!(manager.apply(id, down), TabletPadTransition::ButtonPressed);
    assert_eq!(manager.pressed_button_count(id), 1);
    assert_eq!(
        manager.apply(id, switched),
        TabletPadTransition::ModeChanged
    );
    assert_eq!(manager.pressed_button_count(id), 0);
    assert_eq!(
        manager.apply(id, switched),
        TabletPadTransition::ButtonPressed
    );
}

#[test]
fn tablet_pad_axis_policy_rejects_non_finite_samples() {
    use aurea_desktop_api::input::{InputTabletPadAxisSource, InputTabletPadEvent};
    let event = InputTabletPadEvent::Ring {
        timestamp: aurea_desktop_api::input::InputEventTimestampMicros(1),
        ring: 0,
        position_degrees: f64::NAN,
        source: InputTabletPadAxisSource::Finger,
        mode: 0,
    };
    assert!(TabletInputManager::normalize_pad_event(event).is_none());
}

#[test]
fn tablet_pad_manager_tracks_buttons_and_axis_lifecycle() {
    use aurea_desktop_api::input::{
        InputButtonState, InputEventTimestampMicros, InputTabletPadAxisSource,
        InputTabletPadEvent as Event,
    };
    let mut manager = TabletPadManager::default();
    let id = InputDeviceId(9);
    let button = |state| Event::Button {
        timestamp: InputEventTimestampMicros(1),
        button: 2,
        state,
        mode: 0,
    };
    assert_eq!(
        manager.apply(id, button(InputButtonState::Pressed)),
        TabletPadTransition::ButtonPressed
    );
    assert_eq!(
        manager.apply(id, button(InputButtonState::Pressed)),
        TabletPadTransition::Unchanged
    );
    assert_eq!(manager.pressed_button_count(id), 1);
    let ring = |position_degrees| Event::Ring {
        timestamp: InputEventTimestampMicros(2),
        ring: 0,
        position_degrees,
        source: InputTabletPadAxisSource::Finger,
        mode: 0,
    };
    assert_eq!(
        manager.apply(id, ring(20.0)),
        TabletPadTransition::AxisStarted
    );
    assert_eq!(
        manager.apply(id, ring(30.0)),
        TabletPadTransition::AxisUpdated
    );
    assert_eq!(
        manager.apply(id, ring(-1.0)),
        TabletPadTransition::AxisEnded
    );
    assert!(manager.remove_device(id));
    assert!(!manager.remove_device(id));
}

fn suppresses_duplicate_proximity_and_tip_transitions() {
    let mut manager = TabletInputManager::default();
    let id = tool(1);
    assert_eq!(
        manager.proximity_in(id),
        TabletToolTransition::EnteredProximity
    );
    assert_eq!(manager.proximity_in(id), TabletToolTransition::Unchanged);
    assert_eq!(manager.set_tip(id, true), TabletToolTransition::TipPressed);
    assert_eq!(manager.set_tip(id, true), TabletToolTransition::Unchanged);
    assert_eq!(
        manager.set_tip(id, false),
        TabletToolTransition::TipReleased
    );
}

#[test]
fn rejects_tip_and_button_events_outside_proximity() {
    let mut manager = TabletInputManager::default();
    let id = tool(1);
    assert_eq!(manager.set_tip(id, true), TabletToolTransition::Rejected);
    assert_eq!(
        manager.set_button(id, 0, true),
        TabletToolTransition::Rejected
    );
}

#[test]
fn proximity_out_clears_held_tip_and_buttons() {
    let mut manager = TabletInputManager::default();
    let id = tool(1);
    manager.proximity_in(id);
    manager.set_tip(id, true);
    manager.set_button(id, 0, true);
    assert_eq!(
        manager.proximity_out(id),
        TabletToolTransition::LeftProximity
    );
    assert_eq!(manager.set_tip(id, false), TabletToolTransition::Rejected);
    assert_eq!(
        manager.set_button(id, 0, false),
        TabletToolTransition::Rejected
    );
    assert!(!manager.is_in_proximity(id));
}

#[test]
fn disconnect_removes_only_the_selected_tablet_tools() {
    let mut manager = TabletInputManager::default();
    manager.proximity_in(tool(1));
    manager.proximity_in(tool(2));
    assert_eq!(manager.remove_device(InputDeviceId(1)), 1);
    assert_eq!(manager.tool_count(), 1);
    assert!(manager.is_in_proximity(tool(2)));
}
