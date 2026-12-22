// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-specific input adapters feeding the shared interaction policy.

pub mod mouse;
pub mod pen;
pub mod touchpad;
pub mod touchscreen;

/// Backend-independent physical origin of a pointer scroll event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollSource {
    Wheel,
    Finger,
    Continuous,
    WheelTilt,
}

/// Direction metadata for one physical scroll axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollDirection {
    Identical,
    Inverted,
}
