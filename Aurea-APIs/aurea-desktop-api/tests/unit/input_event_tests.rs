// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-desktop-api
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use crate::input::{BackendInstanceId, DeviceRuntimeKey};

fn device() -> DeviceInstanceId {
    DeviceInstanceId::new(DeviceRuntimeKey::new(BackendInstanceId(4), 12), 3)
}

#[test]
fn mapping_preserves_connection_sequence_and_frame() {
    let event = InputEventEnvelope::new(device(), InputEventSequence(9), Some(2), 41_u32);
    let mapped = event.map(|value| value.to_string());

    assert_eq!(mapped.device(), device());
    assert_eq!(mapped.sequence(), InputEventSequence(9));
    assert_eq!(mapped.frame(), Some(2));
    assert_eq!(mapped.payload(), "41");
}

#[test]
fn envelope_keeps_payload_and_lineage_together_when_split() {
    let event = InputEventEnvelope::new(device(), InputEventSequence(1), None, "key-down");
    let (source, sequence, frame, payload) = event.into_parts();

    assert_eq!(source, device());
    assert_eq!(sequence, InputEventSequence(1));
    assert_eq!(frame, None);
    assert_eq!(payload, "key-down");
}

#[test]
fn normalized_events_keep_timestamp_and_physical_codes() {
    let event = InputEvent::KeyboardKey {
        timestamp: InputEventTimestampMicros(123_456),
        key_code: 30,
        state: InputButtonState::Pressed,
    };

    assert_eq!(event.timestamp(), InputEventTimestampMicros(123_456));
    assert!(matches!(
        event,
        InputEvent::KeyboardKey {
            key_code: 30,
            state: InputButtonState::Pressed,
            ..
        }
    ));
}

#[test]
fn touch_events_preserve_slot_coordinates_and_timestamp() {
    let down = InputEvent::TouchDown {
        timestamp: InputEventTimestampMicros(987_654),
        slot: u32::MAX,
        x: 0.25,
        y: 0.75,
    };

    assert_eq!(down.timestamp(), InputEventTimestampMicros(987_654));
    assert!(matches!(
        down,
        InputEvent::TouchDown {
            slot: u32::MAX,
            x: 0.25,
            y: 0.75,
            ..
        }
    ));

    let motion = InputEvent::TouchMotion {
        timestamp: InputEventTimestampMicros(987_777),
        slot: u32::MAX,
        x: 0.5,
        y: 0.5,
    };
    assert!(matches!(
        motion,
        InputEvent::TouchMotion { slot: u32::MAX, .. }
    ));

    let up = InputEvent::TouchUp {
        timestamp: InputEventTimestampMicros(987_999),
        slot: u32::MAX,
    };
    assert_eq!(up.timestamp(), InputEventTimestampMicros(987_999));
    assert!(matches!(up, InputEvent::TouchUp { slot: u32::MAX, .. }));
}

#[test]
fn pointer_axis_can_preserve_high_resolution_and_direction() {
    let axis = PointerAxis {
        horizontal: None,
        vertical: Some(1.0),
        horizontal_v120: None,
        vertical_v120: Some(30),
        source: InputAxisSource::Wheel,
        horizontal_direction: InputAxisDirection::Identical,
        vertical_direction: InputAxisDirection::Inverted,
    };

    assert_eq!(axis.vertical_v120, Some(30));
    assert_eq!(axis.vertical_direction, InputAxisDirection::Inverted);
}
