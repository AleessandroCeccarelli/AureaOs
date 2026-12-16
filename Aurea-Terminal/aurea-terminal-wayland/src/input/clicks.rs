// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal input adapters
// Copyright (C) 2026 Alessandro Ceccarelli

//! Single, double and triple click detection.

/// Maximum gap between clicks of one sequence, in milliseconds.
pub const MULTI_CLICK_INTERVAL_MS: u32 = 400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickCount {
    Single,
    Double,
    Triple,
}

/// Counts consecutive clicks on the same cell.
#[derive(Debug, Default)]
pub struct ClickTracker {
    last: Option<(u32, usize, usize, ClickCount)>,
}

impl ClickTracker {
    /// Register a press at `time_ms` (compositor timestamp) on a cell.
    pub fn press(&mut self, time_ms: u32, row: usize, column: usize) -> ClickCount {
        let count = match self.last {
            Some((previous, previous_row, previous_column, count))
                if previous_row == row
                    && previous_column == column
                    && time_ms.wrapping_sub(previous) <= MULTI_CLICK_INTERVAL_MS =>
            {
                match count {
                    ClickCount::Single => ClickCount::Double,
                    ClickCount::Double => ClickCount::Triple,
                    ClickCount::Triple => ClickCount::Single,
                }
            }
            _ => ClickCount::Single,
        };
        self.last = Some((time_ms, row, column, count));
        count
    }

    pub fn reset(&mut self) {
        self.last = None;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/input_clicks_tests.rs"]
mod tests;
