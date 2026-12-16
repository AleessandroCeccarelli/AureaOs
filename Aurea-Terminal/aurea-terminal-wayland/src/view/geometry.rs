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

/// CSS-style points to device pixels at 96 dpi.
pub fn points_to_pixels(points: f32) -> f32 {
    points * 96.0 / 72.0
}

#[cfg(test)]
#[path = "../../tests/unit/view_geometry_tests.rs"]
mod tests;
