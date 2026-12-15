// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validated terminal character-grid and pixel dimensions.

/// Initial terminal height in character cells.
pub const DEFAULT_ROWS: u16 = 24;
/// Initial terminal width in character cells.
pub const DEFAULT_COLUMNS: u16 = 80;

/// Dimensions passed to the PTY with TIOCSWINSZ.
///
/// Zero character dimensions are rejected because a PTY with an empty grid
/// is not useful to a shell. Pixel dimensions may be zero when unavailable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalSize {
    rows: u16,
    columns: u16,
    pixel_width: u16,
    pixel_height: u16,
}

impl TerminalSize {
    /// Creates dimensions with a non-empty character grid.
    pub const fn new(rows: u16, columns: u16, pixel_width: u16, pixel_height: u16) -> Option<Self> {
        if rows == 0 || columns == 0 {
            return None;
        }
        Some(Self {
            rows,
            columns,
            pixel_width,
            pixel_height,
        })
    }

    /// Creates the standard initial 80×24 terminal grid.
    pub const fn default_grid() -> Self {
        Self {
            rows: DEFAULT_ROWS,
            columns: DEFAULT_COLUMNS,
            pixel_width: 0,
            pixel_height: 0,
        }
    }

    pub const fn rows(self) -> u16 {
        self.rows
    }
    pub const fn columns(self) -> u16 {
        self.columns
    }
    pub const fn pixel_width(self) -> u16 {
        self.pixel_width
    }
    pub const fn pixel_height(self) -> u16 {
        self.pixel_height
    }
}

impl Default for TerminalSize {
    fn default() -> Self {
        Self::default_grid()
    }
}

#[cfg(test)]
#[path = "../tests/unit/size_tests.rs"]
mod tests;
