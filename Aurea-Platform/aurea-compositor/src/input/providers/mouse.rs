// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Normalized mouse samples. Native pointer delivery remains in the compositor.

/// Mouse input after provider-specific event decoding.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MouseSample {
    Motion {
        delta_x: f64,
        delta_y: f64,
    },
    Button {
        code: u32,
        pressed: bool,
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
}
