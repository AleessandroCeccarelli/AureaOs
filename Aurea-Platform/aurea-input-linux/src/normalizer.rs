// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Converts supported native libinput event families into AureaOS contracts.

use aurea_desktop_api::input::{
    InputAxisDirection, InputAxisSource, InputButtonState, InputEvent as AureaInputEvent,
    InputEventTimestampMicros, PointerAxis,
};
use input::{
    Event,
    event::{
        Event as LibinputEvent,
        keyboard::{KeyboardEvent, KeyboardEventTrait, KeyState},
        pointer::{
            Axis, AxisSource, ButtonState, PointerAxisEvent, PointerButtonEvent, PointerEvent,
            PointerEventTrait, PointerMotionEvent,
        },
        touch::{
            TouchEvent, TouchEventPosition, TouchEventSlot, TouchEventTrait,
        },
        gesture::{
            GestureEndEvent, GestureEvent, GestureEventCoordinates, GestureEventTrait,
            GesturePinchEvent, GesturePinchEventTrait, GestureSwipeEvent,
        },
    },
};

/// Converts supported raw provider events into technology-independent payloads.
///
/// Device lifecycle, absolute motion, gesture, tablet and switch events remain
/// unsupported until their complete AureaOS contracts and device-lineage
/// handling are implemented. Touch events preserve their native contact slots
/// and are normalized to unit coordinates at this boundary.
pub fn normalize_event(event: Event) -> Option<AureaInputEvent> {
    match event {
        LibinputEvent::Keyboard(KeyboardEvent::Key(event)) => {
            Some(AureaInputEvent::KeyboardKey {
                timestamp: InputEventTimestampMicros(event.time_usec()),
                key_code: event.key(),
                state: match event.key_state() {
                    KeyState::Pressed => InputButtonState::Pressed,
                    KeyState::Released => InputButtonState::Released,
                },
            })
        }
        LibinputEvent::Pointer(PointerEvent::Motion(event)) => {
            Some(normalize_pointer_motion(event))
        }
        LibinputEvent::Pointer(PointerEvent::Button(event)) => {
            Some(normalize_pointer_button(event))
        }
        LibinputEvent::Pointer(PointerEvent::Axis(event)) => {
            Some(normalize_pointer_axis(event))
        }
        LibinputEvent::Touch(event) => normalize_touch_event(event),
        LibinputEvent::Gesture(event) => normalize_gesture_event(event),
        _ => None,
    }
}



fn normalize_gesture_event(event: GestureEvent) -> Option<AureaInputEvent> {
    use aurea_desktop_api::input::{InputGestureKind, InputGesturePhase};

    let (kind, phase, timestamp, fingers, delta, scale, angle, cancelled) = match event {
        GestureEvent::Swipe(event) => match event {
            GestureSwipeEvent::Begin(event) => (
                InputGestureKind::Swipe, InputGesturePhase::Begin,
                event.time_usec(), event.finger_count(), None, None, None, None,
            ),
            GestureSwipeEvent::Update(event) => (
                InputGestureKind::Swipe, InputGesturePhase::Update,
                event.time_usec(), event.finger_count(),
                Some((event.dx(), event.dy())), None, None, None,
            ),
            GestureSwipeEvent::End(event) => (
                InputGestureKind::Swipe, InputGesturePhase::End,
                event.time_usec(), event.finger_count(), None, None, None,
                Some(event.cancelled()),
            ),
            _ => return None,
        },
        GestureEvent::Pinch(event) => match event {
            GesturePinchEvent::Begin(event) => (
                InputGestureKind::Pinch, InputGesturePhase::Begin,
                event.time_usec(), event.finger_count(), None,
                Some(1.0), Some(0.0), None,
            ),
            GesturePinchEvent::Update(event) => (
                InputGestureKind::Pinch, InputGesturePhase::Update,
                event.time_usec(), event.finger_count(),
                Some((event.dx(), event.dy())),
                finite(event.scale()), finite(event.angle_delta()), None,
            ),
            GesturePinchEvent::End(event) => (
                InputGestureKind::Pinch, InputGesturePhase::End,
                event.time_usec(), event.finger_count(), None, None, None,
                Some(event.cancelled()),
            ),
            _ => return None,
        },
        _ => return None,
    };

    let (delta_x, delta_y) = delta
        .map(|(x, y)| (finite(x), finite(y)))
        .map_or((None, None), |(x, y)| (x, y));

    Some(AureaInputEvent::Gesture {
        timestamp: InputEventTimestampMicros(timestamp),
        kind,
        phase,
        fingers: fingers.max(0) as u32,
        delta_x,
        delta_y,
        scale,
        angle_delta_degrees: angle,
        cancelled,
    })
}

fn normalize_touch_event(event: TouchEvent) -> Option<AureaInputEvent> {
    match event {
        TouchEvent::Down(event) => Some(AureaInputEvent::TouchDown {
            timestamp: InputEventTimestampMicros(event.time_usec()),
            slot: touch_slot(event.seat_slot()),
            x: unit_coordinate(event.x_transformed(1))?,
            y: unit_coordinate(event.y_transformed(1))?,
        }),
        TouchEvent::Motion(event) => Some(AureaInputEvent::TouchMotion {
            timestamp: InputEventTimestampMicros(event.time_usec()),
            slot: touch_slot(event.seat_slot()),
            x: unit_coordinate(event.x_transformed(1))?,
            y: unit_coordinate(event.y_transformed(1))?,
        }),
        TouchEvent::Up(event) => Some(AureaInputEvent::TouchUp {
            timestamp: InputEventTimestampMicros(event.time_usec()),
            slot: touch_slot(event.seat_slot()),
        }),
        TouchEvent::Cancel(event) => Some(AureaInputEvent::TouchCancel {
            timestamp: InputEventTimestampMicros(event.time_usec()),
        }),
        TouchEvent::Frame(event) => Some(AureaInputEvent::TouchFrame {
            timestamp: InputEventTimestampMicros(event.time_usec()),
        }),
    }
}

fn touch_slot(slot: u32) -> i32 {
    slot.min(i32::MAX as u32) as i32
}

fn unit_coordinate(value: f64) -> Option<f64> {
    value.is_finite().then_some(value.clamp(0.0, 1.0))
}

fn normalize_pointer_motion(event: PointerMotionEvent) -> AureaInputEvent {
    AureaInputEvent::PointerMotion {
        timestamp: InputEventTimestampMicros(event.time_usec()),
        delta_x: event.dx(),
        delta_y: event.dy(),
        unaccelerated_delta_x: event.dx_unaccelerated(),
        unaccelerated_delta_y: event.dy_unaccelerated(),
    }
}

fn normalize_pointer_button(event: PointerButtonEvent) -> AureaInputEvent {
    AureaInputEvent::PointerButton {
        timestamp: InputEventTimestampMicros(event.time_usec()),
        button_code: event.button(),
        state: match event.button_state() {
            ButtonState::Pressed => InputButtonState::Pressed,
            ButtonState::Released => InputButtonState::Released,
        },
    }
}

fn normalize_pointer_axis(event: input::event::pointer::PointerAxisEvent) -> AureaInputEvent {
    // input 0.9.1 exposes discrete wheel clicks, not Wayland v120 units.
    // Convert each physical click to the protocol's 120-unit representation.
    let discrete_v120 = |axis| {
        event
            .axis_value_discrete(axis)
            .filter(|value| value.is_finite())
            .map(|value| (value * 120.0).round() as i32)
    };

    let source = match event.axis_source() {
        AxisSource::Wheel => InputAxisSource::Wheel,
        AxisSource::Finger => InputAxisSource::Finger,
        AxisSource::Continuous => InputAxisSource::Continuous,
        AxisSource::WheelTilt => InputAxisSource::WheelTilt,
    };

    AureaInputEvent::PointerAxis {
        timestamp: InputEventTimestampMicros(event.time_usec()),
        axis: PointerAxis {
            horizontal: finite(event.axis_value(Axis::Horizontal)),
            vertical: finite(event.axis_value(Axis::Vertical)),
            horizontal_v120: discrete_v120(Axis::Horizontal),
            vertical_v120: discrete_v120(Axis::Vertical),
            source,
            // libinput 0.9.1 does not expose per-axis relative direction.
            horizontal_direction: InputAxisDirection::Identical,
            vertical_direction: InputAxisDirection::Identical,
        },
    }
}

fn finite(value: f64) -> Option<f64> {
    value.is_finite().then_some(value)
}
