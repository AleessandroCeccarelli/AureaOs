// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

/// Character-grid dimensions used to size a PTY.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TerminalSize {
    columns: u16,
    rows: u16,
    pixel_width: u16,
    pixel_height: u16,
}

impl TerminalSize {
    pub const DEFAULT: Self = Self {
        columns: 100,
        rows: 30,
        pixel_width: 0,
        pixel_height: 0,
    };

    pub const fn new(columns: u16, rows: u16, pixel_width: u16, pixel_height: u16) -> Option<Self> {
        if columns == 0 || rows == 0 {
            return None;
        }
        Some(Self { columns, rows, pixel_width, pixel_height })
    }

    pub const fn columns(self) -> u16 { self.columns }
    pub const fn rows(self) -> u16 { self.rows }
    pub const fn pixel_width(self) -> u16 { self.pixel_width }
    pub const fn pixel_height(self) -> u16 { self.pixel_height }
}

impl Default for TerminalSize {
    fn default() -> Self { Self::DEFAULT }
}
