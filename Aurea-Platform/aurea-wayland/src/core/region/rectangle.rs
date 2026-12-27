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
    pub(super) const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}
