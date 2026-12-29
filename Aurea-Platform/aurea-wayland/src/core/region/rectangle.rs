// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Surface-local rectangle values used by wl_region.

/// One protocol rectangle. Coordinates are kept signed and unclipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RegionRectangle {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl RegionRectangle {
    /// Whether this rectangle has positive dimensions as required by wl_region.
    /// Coordinates may be negative; the far edges are evaluated in i64 by consumers.
    pub const fn is_valid(&self) -> bool {
        self.width > 0 && self.height > 0
    }

    /// Returns the exclusive right edge without signed 32-bit overflow.
    pub const fn right_exclusive(&self) -> i64 {
        self.x as i64 + self.width as i64
    }

    /// Returns the exclusive bottom edge without signed 32-bit overflow.
    pub const fn bottom_exclusive(&self) -> i64 {
        self.y as i64 + self.height as i64
    }

    pub(super) const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}
