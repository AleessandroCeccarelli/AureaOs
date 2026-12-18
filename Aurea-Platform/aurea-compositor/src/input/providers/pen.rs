// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pen/tablet samples preserving tool-specific axes and proximity.

/// Pen input after tablet-tool event decoding.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PenSample {
    Proximity { in_range: bool },
    Motion { x: f64, y: f64 },
    Tip { pressed: bool },
    BarrelButton { button: u32, pressed: bool },
    Axes { pressure: f64, tilt_x: f64, tilt_y: f64, rotation: f64 },
}
