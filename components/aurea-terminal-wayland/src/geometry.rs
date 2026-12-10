// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window geometry
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validated logical and physical window geometry for HiDPI-aware presentation.

use crate::{DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH, MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogicalSize {
    pub width: u32,
    pub height: u32,
}

impl LogicalSize {
    pub const DEFAULT: Self = Self {
        width: DEFAULT_WINDOW_WIDTH,
        height: DEFAULT_WINDOW_HEIGHT,
    };

    pub const MINIMUM: Self = Self {
        width: MIN_WINDOW_WIDTH,
        height: MIN_WINDOW_HEIGHT,
    };

    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            width: if width < MIN_WINDOW_WIDTH {
                MIN_WINDOW_WIDTH
            } else {
                width
            },
            height: if height < MIN_WINDOW_HEIGHT {
                MIN_WINDOW_HEIGHT
            } else {
                height
            },
        }
    }

    pub const fn physical(self, scale: u32) -> PhysicalSize {
        let scale = if scale == 0 { 1 } else { scale };
        PhysicalSize {
            width: self.width.saturating_mul(scale),
            height: self.height.saturating_mul(scale),
        }
    }
}

impl Default for LogicalSize {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalSize {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalGridSize {
    pub columns: u16,
    pub rows: u16,
    pub cell_width: u16,
    pub cell_height: u16,
}

impl TerminalGridSize {
    /// Derive character-cell geometry from physical pixels, never returning
    /// a zero-sized PTY grid even during transient compositor configurations.
    pub fn from_pixels(size: PhysicalSize, cell_width: u16, cell_height: u16) -> Self {
        let cell_width = cell_width.max(1);
        let cell_height = cell_height.max(1);
        let columns = (size.width / u32::from(cell_width)).clamp(1, u32::from(u16::MAX)) as u16;
        let rows = (size.height / u32::from(cell_height)).clamp(1, u32::from(u16::MAX)) as u16;
        Self {
            columns,
            rows,
            cell_width,
            cell_height,
        }
    }
}
