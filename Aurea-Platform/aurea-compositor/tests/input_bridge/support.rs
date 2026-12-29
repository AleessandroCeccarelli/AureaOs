// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! A seat that records what it was told, and event constructors.

use aurea_compositor::service::input_bridge::SeatPort;
use aurea_desktop_api::input::{
    InputAxisDirection, InputAxisSource, InputButtonState, InputEvent, InputEventTimestampMicros,
    PointerAxis,
};
use aurea_wayland::{KeyboardModifiers, SeatError};

#[derive(Debug, PartialEq)]
pub enum Call {
    PointerFocus(Option<(u32, f64, f64)>),
    KeyboardFocus(Option<u32>),
    Motion(f64, f64),
    Button(u32, bool),
    Axis(bool, f64),
    Key(u32, bool),
    Modifiers(KeyboardModifiers),
}

#[derive(Default)]
pub struct RecordingSeat {
    pub calls: Vec<Call>,
    /// Surfaces the seat has forgotten: focusing them fails.
    pub dead: Vec<u32>,
}

impl RecordingSeat {
    pub fn clear(&mut self) {
        self.calls.clear();
    }

    pub fn last_keyboard_focus(&self) -> Option<Option<u32>> {
        self.calls.iter().rev().find_map(|call| match call {
            Call::KeyboardFocus(surface) => Some(*surface),
            _ => None,
        })
    }
}

impl SeatPort for RecordingSeat {
    type Surface = u32;

    fn set_pointer_focus(&mut self, surface: Option<(&u32, f64, f64)>) -> Result<(), SeatError> {
        if let Some((id, _, _)) = surface
            && self.dead.contains(id)
        {
            return Err(SeatError::UnknownSurface);
        }
        self.calls
            .push(Call::PointerFocus(surface.map(|(id, x, y)| (*id, x, y))));
        Ok(())
    }

    fn set_keyboard_focus(&mut self, surface: Option<&u32>) -> Result<(), SeatError> {
        if let Some(id) = surface
            && self.dead.contains(id)
        {
            return Err(SeatError::UnknownSurface);
        }
        self.calls.push(Call::KeyboardFocus(surface.copied()));
        Ok(())
    }

    fn pointer_motion(&mut self, _time_ms: u32, x: f64, y: f64) {
        self.calls.push(Call::Motion(x, y));
    }

    fn pointer_button(&mut self, _time_ms: u32, button: u32, pressed: bool) {
        self.calls.push(Call::Button(button, pressed));
    }

    fn pointer_axis(&mut self, _time_ms: u32, vertical: bool, value: f64) {
        self.calls.push(Call::Axis(vertical, value));
    }

    fn keyboard_key(&mut self, _time_ms: u32, key: u32, pressed: bool) {
        self.calls.push(Call::Key(key, pressed));
    }

    fn keyboard_modifiers(&mut self, modifiers: KeyboardModifiers) {
        self.calls.push(Call::Modifiers(modifiers));
    }
}

fn at(millis: u64) -> InputEventTimestampMicros {
    InputEventTimestampMicros(millis * 1000)
}

fn state(pressed: bool) -> InputButtonState {
    if pressed {
        InputButtonState::Pressed
    } else {
        InputButtonState::Released
    }
}

pub fn motion(dx: f64, dy: f64) -> InputEvent {
    InputEvent::PointerMotion {
        timestamp: at(1),
        delta_x: dx,
        delta_y: dy,
        unaccelerated_delta_x: dx,
        unaccelerated_delta_y: dy,
    }
}

pub fn button(code: u32, pressed: bool) -> InputEvent {
    InputEvent::PointerButton {
        timestamp: at(2),
        button_code: code,
        state: state(pressed),
    }
}

pub fn key(code: u32, pressed: bool) -> InputEvent {
    InputEvent::KeyboardKey {
        timestamp: at(3),
        key_code: code,
        state: state(pressed),
    }
}

pub fn scroll(vertical: Option<f64>, horizontal: Option<f64>) -> InputEvent {
    InputEvent::PointerAxis {
        timestamp: at(4),
        axis: PointerAxis {
            horizontal,
            vertical,
            horizontal_v120: None,
            vertical_v120: None,
            source: InputAxisSource::Wheel,
            horizontal_direction: InputAxisDirection::Identical,
            vertical_direction: InputAxisDirection::Identical,
        },
    }
}
