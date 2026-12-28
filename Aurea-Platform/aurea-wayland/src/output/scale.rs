// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Fractional scale, the integer clients see, and the logical rectangle.

use super::description::WaylandOutputDescription;

/// Scales are fractions of this: 120 is 100%, 180 is 150%, 480 is 400%.
/// The same denominator as the shared display contract and
/// `wp_fractional_scale_v1`.
pub const OUTPUT_SCALE_DENOMINATOR: u32 = 120;

/// What `wl_output.scale` carries: the scale rounded up, never below 1.
pub const fn integer_scale(scale_120: u32) -> i32 {
    let rounded = scale_120.div_ceil(OUTPUT_SCALE_DENOMINATOR);
    if rounded == 0 { 1 } else { rounded as i32 }
}

/// An output's rectangle in the compositor's logical coordinate space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogicalRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// The logical rectangle of an output: the mode size after rotation, divided
/// by the scale and rounded to the nearest pixel (never below 1).
pub fn logical_rect(output: &WaylandOutputDescription) -> LogicalRect {
    let (mut width, mut height) = (output.mode.width_px, output.mode.height_px);
    if output.transform.swaps_axes() {
        std::mem::swap(&mut width, &mut height);
    }
    LogicalRect {
        x: output.position.0,
        y: output.position.1,
        width: divide_by_scale(width, output.scale_120),
        height: divide_by_scale(height, output.scale_120),
    }
}

fn divide_by_scale(pixels: u32, scale_120: u32) -> i32 {
    let denominator = u64::from(scale_120.max(1));
    let scaled = u64::from(pixels) * u64::from(OUTPUT_SCALE_DENOMINATOR);
    let rounded = (scaled + denominator / 2) / denominator;
    i32::try_from(rounded).unwrap_or(i32::MAX).max(1)
}
