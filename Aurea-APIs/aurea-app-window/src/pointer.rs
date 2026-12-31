// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

/// The buttons of a pointing device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerButton {
    Left,
    Right,
    Middle,
    /// Another button, by its Linux evdev code.
    Other(u32),
}

impl PointerButton {
    const BTN_LEFT: u32 = 0x110;
    const BTN_RIGHT: u32 = 0x111;
    const BTN_MIDDLE: u32 = 0x112;

    /// From the Linux evdev code that `wl_pointer.button` carries.
    pub const fn from_evdev(code: u32) -> Self {
        match code {
            Self::BTN_LEFT => Self::Left,
            Self::BTN_RIGHT => Self::Right,
            Self::BTN_MIDDLE => Self::Middle,
            other => Self::Other(other),
        }
    }
}

/// What the pointer did over the window; positions are logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerEvent {
    Entered {
        x: f64,
        y: f64,
    },
    Moved {
        x: f64,
        y: f64,
    },
    Left,
    Button {
        /// The compositor's timestamp in milliseconds.
        time_ms: u32,
        button: PointerButton,
        pressed: bool,
        x: f64,
        y: f64,
    },
}
