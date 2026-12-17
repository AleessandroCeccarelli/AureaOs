// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Theme tokens may be translucent; the CPU chrome paints opaque pixels.

use crate::Color;

/// `color` composited over an opaque `background`.
pub fn flatten(color: Color, background: Color) -> Color {
    let alpha = u32::from(color.alpha);
    let mix = |top: u8, bottom: u8| {
        ((u32::from(top) * alpha + u32::from(bottom) * (255 - alpha)) / 255) as u8
    };
    Color::rgb(
        mix(color.red, background.red),
        mix(color.green, background.green),
        mix(color.blue, background.blue),
    )
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_flatten_tests.rs"]
mod tests;
