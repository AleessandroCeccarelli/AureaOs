// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Normalized touchpad samples, distinct from touchscreen contacts.

/// Touchpad-specific input after libinput decoding.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchpadSample {
    PointerMotion {
        delta_x: f64,
        delta_y: f64,
    },
    Button {
        code: u32,
        pressed: bool,
    },
    Tap {
        fingers: u32,
    },
    Scroll {
        delta_x: f64,
        delta_y: f64,
        horizontal_v120: Option<f64>,
        vertical_v120: Option<f64>,
        source: super::ScrollSource,
        horizontal_direction: super::ScrollDirection,
        vertical_direction: super::ScrollDirection,
    },
    SwipeBegin {
        fingers: u32,
    },
    SwipeUpdate {
        delta_x: f64,
        delta_y: f64,
    },
    PinchBegin {
        fingers: u32,
    },
    PinchUpdate {
        scale: f64,
        rotation: f64,
    },
    HoldBegin {
        fingers: u32,
    },
    GestureEnd {
        cancelled: bool,
    },
}
