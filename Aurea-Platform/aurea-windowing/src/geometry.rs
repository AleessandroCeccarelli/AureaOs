// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Logical window geometry independent of any Wayland coordinate type.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowSize {
    pub width: u32,
    pub height: u32,
}

impl WindowSize {
    /// Geometry records accept every positive client size. Interactive resize
    /// constraints belong to the window-placement policy, not this data type.
    pub const MIN_WIDTH: u32 = 1;
    pub const MIN_HEIGHT: u32 = 1;
    pub const MAX_WIDTH: u32 = 16384;
    pub const MAX_HEIGHT: u32 = 16384;

    pub fn validated(width: u32, height: u32) -> Option<Self> {
        (width >= Self::MIN_WIDTH
            && height >= Self::MIN_HEIGHT
            && width <= Self::MAX_WIDTH
            && height <= Self::MAX_HEIGHT)
            .then_some(Self { width, height })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowGeometry {
    pub x: i32,
    pub y: i32,
    pub size: WindowSize,
}

impl WindowGeometry {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self { x, y, size: WindowSize { width, height } }
    }

    pub fn is_valid(self) -> bool {
        WindowSize::validated(self.size.width, self.size.height).is_some()
    }
}
