// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal input adapters
// Copyright (C) 2026 Alessandro Ceccarelli

//! Smooth-scroll accumulation into whole terminal rows.

/// Rows scrolled per wheel notch (one 120-unit step).
pub const ROWS_PER_NOTCH: f64 = 3.0;

/// Turns fractional pointer-axis values into whole rows, keeping the remainder
/// so touchpads scroll smoothly instead of losing small movements.
#[derive(Debug, Default)]
pub struct WheelAccumulator {
    pending_rows: f64,
}

impl WheelAccumulator {
    /// `pixels` is the Wayland axis value (positive scrolls toward newer output).
    /// `cell_height` converts continuous pixel scrolling to rows.
    pub fn push_pixels(&mut self, pixels: f64, cell_height: u16) -> isize {
        if !pixels.is_finite() || cell_height == 0 {
            return 0;
        }
        self.take(pixels / f64::from(cell_height))
    }

    /// Discrete wheel steps (`value120`: 120 units per notch).
    pub fn push_notches(&mut self, value120: i32) -> isize {
        self.take(f64::from(value120) / 120.0 * ROWS_PER_NOTCH)
    }

    fn take(&mut self, rows: f64) -> isize {
        self.pending_rows += rows;
        let whole = self.pending_rows.trunc();
        self.pending_rows -= whole;
        whole as isize
    }

    pub fn reset(&mut self) {
        self.pending_rows = 0.0;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/input_wheel_tests.rs"]
mod tests;
