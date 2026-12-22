// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Converts the first supported libinput event families into AureaOS contracts.

use aurea_desktop_api::input::{
    InputButtonState, InputEvent as AureaInputEvent, InputEventTimestampMicros,
};
use input::{
    Event,
    event::{
        Event as LibinputEvent,
        keyboard::{KeyboardEvent, KeyboardEventTrait, KeyState},
        pointer::{
            ButtonState, PointerButtonEvent, PointerEvent, PointerEventTrait,
            PointerMotionEvent,
        },
    },
};

/// Converts supported raw provider events into technology-independent payloads.
///
/// Device lifecycle, absolute motion, scroll-axis, touch, gesture, tablet and
/// switch events intentionally return `None` until their complete AureaOS
/// contracts and device-lineage handling are implemented. They are not
/// rewritten as generic events or silently approximated.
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
        _ => None,
    }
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
