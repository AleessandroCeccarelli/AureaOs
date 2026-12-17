// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Surface pixels, font cell metrics and PTY grid size.

use aurea_terminal_core::{CellMetrics, GeometryError, PixelSize, TerminalGeometry};

use crate::font_backend::CellMetrics as FontCellMetrics;

/// Validated PTY geometry for a surface of `width` x `height` pixels.
pub fn geometry_for(
    width: u32,
    height: u32,
    cells: FontCellMetrics,
) -> Result<TerminalGeometry, GeometryError> {
    let pixels = PixelSize::new(width, height).ok_or(GeometryError::GridTooSmall)?;
    let cells =
        CellMetrics::new(cells.cell_width, cells.cell_height).ok_or(GeometryError::GridTooSmall)?;
    TerminalGeometry::from_pixels(pixels, cells)
}

/// Breathing room between the window edge and the terminal grid.
pub const CONTENT_PAD_X: u32 = 14;
pub const CONTENT_PAD_Y: u32 = 8;

/// Device pixels left for the terminal grid below `strip` device pixels of
/// chrome; the padding constants are logical and multiplied by `scale`.
pub fn content_area(width: u32, height: u32, strip: u32, scale: u32) -> (u32, u32) {
    (
        width.saturating_sub(2 * CONTENT_PAD_X * scale),
        height.saturating_sub(strip + 2 * CONTENT_PAD_Y * scale),
    )
}

/// CSS-style points to device pixels at 96 dpi.
pub fn points_to_pixels(points: f32) -> f32 {
    points * 96.0 / 72.0
}

#[cfg(test)]
#[path = "../../tests/unit/view_geometry_tests.rs"]
mod tests;
