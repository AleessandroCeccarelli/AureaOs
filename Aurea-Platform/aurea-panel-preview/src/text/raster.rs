// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

use super::PreviewFontBackend;

/// Draws through the shared UI Paint text engine into the panel's RGBA8 target.
pub(crate) fn draw(
    backend: &PreviewFontBackend,
    pixels: &mut [u8],
    size: (usize, usize),
    text: &str,
    origin_x: i32,
    baseline_y: i32,
    pixel_size: f32,
    color: [u8; 3],
) -> Result<(), String> {
    backend.draw(
        pixels,
        size,
        text,
        origin_x,
        baseline_y,
        pixel_size,
        color,
    )
}

#[cfg(test)]
#[path = "../../tests/unit/text_raster_tests.rs"]
mod tests;
