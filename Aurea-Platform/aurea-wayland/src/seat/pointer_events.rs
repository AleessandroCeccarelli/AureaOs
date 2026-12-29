// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Events sent to a client's `wl_pointer` objects.

use wayland_server::{
    Resource,
    protocol::{
        wl_pointer::{Axis, ButtonState, WlPointer},
        wl_surface::WlSurface,
    },
};

pub fn send_enter(pointer: &WlPointer, serial: u32, surface: &WlSurface, x: f64, y: f64) {
    pointer.enter(serial, surface, x, y);
    send_frame(pointer);
}

pub fn send_leave(pointer: &WlPointer, serial: u32, surface: &WlSurface) {
    pointer.leave(serial, surface);
    send_frame(pointer);
}

pub fn send_motion(pointer: &WlPointer, time_ms: u32, x: f64, y: f64) {
    pointer.motion(time_ms, x, y);
    send_frame(pointer);
}

pub fn send_button(pointer: &WlPointer, serial: u32, time_ms: u32, button: u32, pressed: bool) {
    let state = if pressed {
        ButtonState::Pressed
    } else {
        ButtonState::Released
    };
    pointer.button(serial, time_ms, button, state);
    send_frame(pointer);
}

pub fn send_axis(pointer: &WlPointer, time_ms: u32, vertical: bool, value: f64) {
    let axis = if vertical {
        Axis::VerticalScroll
    } else {
        Axis::HorizontalScroll
    };
    pointer.axis(time_ms, axis, value);
    send_frame(pointer);
}

/// Version 5 groups the events of one hardware event with `frame`.
fn send_frame(pointer: &WlPointer) {
    if pointer.version() >= 5 {
        pointer.frame();
    }
}
