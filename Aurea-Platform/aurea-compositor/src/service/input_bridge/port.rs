// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! What the router needs from the seat.

use aurea_wayland::{KeyboardModifiers, SeatError, WaylandCoreState, WaylandSurfaceId};

/// The seat as the router drives it. A trait so the routing rules can be
/// exercised without a live Wayland connection.
pub trait SeatPort {
    type Surface;

    fn set_pointer_focus(
        &mut self,
        surface: Option<(&Self::Surface, f64, f64)>,
    ) -> Result<(), SeatError>;
    fn set_keyboard_focus(&mut self, surface: Option<&Self::Surface>) -> Result<(), SeatError>;
    fn pointer_motion(&mut self, time_ms: u32, x: f64, y: f64);
    fn set_drag_pointer_position(&mut self, _x: f64, _y: f64) {}
    fn pointer_button(&mut self, time_ms: u32, button: u32, pressed: bool);
    fn pointer_axis(&mut self, time_ms: u32, vertical: bool, value: f64);
    fn keyboard_key(&mut self, time_ms: u32, key: u32, pressed: bool);
    fn keyboard_modifiers(&mut self, modifiers: KeyboardModifiers);
}

impl SeatPort for WaylandCoreState {
    type Surface = WaylandSurfaceId;

    fn set_pointer_focus(
        &mut self,
        surface: Option<(&WaylandSurfaceId, f64, f64)>,
    ) -> Result<(), SeatError> {
        WaylandCoreState::set_pointer_focus(self, surface)
    }

    fn set_keyboard_focus(&mut self, surface: Option<&WaylandSurfaceId>) -> Result<(), SeatError> {
        WaylandCoreState::set_keyboard_focus(self, surface)
    }

    fn pointer_motion(&mut self, time_ms: u32, x: f64, y: f64) {
        WaylandCoreState::pointer_motion(self, time_ms, x, y);
    }

    fn set_drag_pointer_position(&mut self, x: f64, y: f64) {
        WaylandCoreState::set_drag_pointer_position(self, x, y);
    }

    fn pointer_button(&mut self, time_ms: u32, button: u32, pressed: bool) {
        WaylandCoreState::pointer_button(self, time_ms, button, pressed);
    }

    fn pointer_axis(&mut self, time_ms: u32, vertical: bool, value: f64) {
        WaylandCoreState::pointer_axis(self, time_ms, vertical, value);
    }

    fn keyboard_key(&mut self, time_ms: u32, key: u32, pressed: bool) {
        WaylandCoreState::keyboard_key(self, time_ms, key, pressed);
    }

    fn keyboard_modifiers(&mut self, modifiers: KeyboardModifiers) {
        WaylandCoreState::keyboard_modifiers(self, modifiers);
    }
}
