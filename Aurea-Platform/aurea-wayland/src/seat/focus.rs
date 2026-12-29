// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Which surface the pointer and the keyboard are on.

use crate::WaylandSurfaceId;

/// The surface a device is currently delivering to.
#[derive(Debug, Default)]
pub struct SeatFocus {
    pub keyboard: Option<WaylandSurfaceId>,
    pub pointer: Option<WaylandSurfaceId>,
}

/// Modifier state sent with keyboard focus and every change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyboardModifiers {
    pub depressed: u32,
    pub latched: u32,
    pub locked: u32,
    pub group: u32,
}

/// How fast a held key repeats, in the terms `wl_keyboard.repeat_info` uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyRepeat {
    /// Characters per second; 0 disables repeat.
    pub rate: i32,
    /// Milliseconds before repeat starts.
    pub delay: i32,
}

impl Default for KeyRepeat {
    fn default() -> Self {
        Self {
            rate: 25,
            delay: 600,
        }
    }
}
