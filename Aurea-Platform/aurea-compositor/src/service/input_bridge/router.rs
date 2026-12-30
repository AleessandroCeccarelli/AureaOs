// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The decisions for each input event.

use std::hash::Hash;

use aurea_desktop_api::input::{InputButtonState, InputEvent, PointerAxis};

use super::{
    hit_test::window_at, modifiers::ModifierTracker, pointer::PointerPosition, port::SeatPort,
};
use crate::service::window_bridge::WindowBridge;

/// What an event turned into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoutedInput {
    /// Sent to the seat.
    Delivered,
    /// Not an event the seat has a use for yet (touch, tablet, gestures).
    Ignored,
}

/// Routes keyboard and pointer events to the seat: pointer position and
/// focus, click to focus, keyboard focus following the focused window.
#[derive(Debug, Default)]
pub struct InputRouter {
    pointer: PointerPosition,
    modifiers: ModifierTracker,
}

impl InputRouter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the area the pointer moves in (the extent of the displays).
    pub fn set_pointer_area(&mut self, width: u32, height: u32) {
        self.pointer.set_area(width, height);
    }

    /// Sets the displays the pointer moves over, in compositor coordinates.
    pub fn set_pointer_areas(&mut self, areas: Vec<super::pointer::PointerArea>) {
        self.pointer.set_areas(areas);
    }

    /// The display the pointer is on, for placing new windows. `None` while
    /// there are no displays.
    pub fn display_under_pointer(&self) -> Option<super::pointer::PointerArea> {
        self.pointer.area_under()
    }

    pub fn pointer(&self) -> &PointerPosition {
        &self.pointer
    }

    /// Applies one event.
    pub fn route<S, P>(
        &mut self,
        bridge: &mut WindowBridge<S>,
        seat: &mut P,
        event: InputEvent,
    ) -> RoutedInput
    where
        S: Clone + Eq + Hash,
        P: SeatPort<Surface = S>,
    {
        let time = event.timestamp().0 / 1000;
        let time_ms = time as u32;
        match event {
            InputEvent::PointerMotion {
                delta_x, delta_y, ..
            } => {
                self.pointer.move_by(delta_x, delta_y);
                self.point_at_pointer(bridge, seat, time_ms);
            }
            InputEvent::PointerButton {
                button_code, state, ..
            } => {
                let pressed = state == InputButtonState::Pressed;
                if pressed {
                    self.click_to_focus(bridge);
                    // The client must have the keyboard before it sees the click.
                    self.sync_keyboard_focus(bridge, seat);
                }
                seat.pointer_button(time_ms, button_code, pressed);
            }
            InputEvent::PointerAxis { axis, .. } => self.scroll(seat, time_ms, axis),
            InputEvent::KeyboardKey {
                key_code, state, ..
            } => {
                let pressed = state == InputButtonState::Pressed;
                seat.keyboard_key(time_ms, key_code, pressed);
                if let Some(modifiers) = self.modifiers.key(key_code, pressed) {
                    seat.keyboard_modifiers(modifiers);
                }
            }
            _ => return RoutedInput::Ignored,
        }
        self.sync_keyboard_focus(bridge, seat);
        RoutedInput::Delivered
    }

    /// Gives the keyboard to the focused window. Call it after anything that
    /// can change the focus (a window mapped or closed), not only after input.
    pub fn sync_keyboard_focus<S, P>(&mut self, bridge: &WindowBridge<S>, seat: &mut P)
    where
        S: Clone + Eq + Hash,
        P: SeatPort<Surface = S>,
    {
        let focused = bridge
            .windowing()
            .focused_window()
            .and_then(|window| bridge.surface_of(window));
        if seat.set_keyboard_focus(focused).is_err() {
            // The surface is gone: nobody has the keyboard until a window does.
            let _ = seat.set_keyboard_focus(None);
        }
    }

    fn point_at_pointer<S, P>(&mut self, bridge: &WindowBridge<S>, seat: &mut P, time_ms: u32)
    where
        S: Clone + Eq + Hash,
        P: SeatPort<Surface = S>,
    {
        seat.set_drag_pointer_position(self.pointer.x(), self.pointer.y());
        let hit = window_at(bridge, self.pointer.x(), self.pointer.y());
        let focused = hit.as_ref().is_some_and(|hit| {
            seat.set_pointer_focus(Some((&hit.surface, hit.local_x, hit.local_y)))
                .is_ok()
        });
        match hit {
            Some(hit) if focused => seat.pointer_motion(time_ms, hit.local_x, hit.local_y),
            _ => {
                let _ = seat.set_pointer_focus(None);
            }
        }
    }

    fn click_to_focus<S: Clone + Eq + Hash>(&mut self, bridge: &mut WindowBridge<S>) {
        if let Some(hit) = window_at(bridge, self.pointer.x(), self.pointer.y()) {
            // A click is user input, so the activation is trusted.
            let _ = bridge.activate(&hit.surface, true);
        }
    }

    fn scroll<P: SeatPort>(&mut self, seat: &mut P, time_ms: u32, axis: PointerAxis) {
        if let Some(value) = axis.vertical.filter(|value| value.is_finite()) {
            seat.pointer_axis(time_ms, true, value);
        }
        if let Some(value) = axis.horizontal.filter(|value| value.is_finite()) {
            seat.pointer_axis(time_ms, false, value);
        }
    }
}
