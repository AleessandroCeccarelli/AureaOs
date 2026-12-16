// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal input adapters
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pixel position to terminal cell.

/// Zero-based visible cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridPoint {
    pub row: usize,
    pub column: usize,
}

/// Map a surface position to a visible cell, clamping to the grid.
///
/// Positions left of or above the grid land on the first cell, positions past
/// the end on the last one, which makes drag-selection past the window edge
/// behave naturally.
pub fn cell_at(
    x: f64,
    y: f64,
    cell_width: u16,
    cell_height: u16,
    columns: u16,
    rows: u16,
) -> GridPoint {
    let axis = |position: f64, cell: u16, count: u16| -> usize {
        if !position.is_finite() || position <= 0.0 || cell == 0 || count == 0 {
            return 0;
        }
        ((position / f64::from(cell)) as usize).min(usize::from(count) - 1)
    };
    GridPoint {
        row: axis(y, cell_height, rows),
        column: axis(x, cell_width, columns),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/input_hit_tests.rs"]
mod tests;
