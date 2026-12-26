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
        Self {
            x,
            y,
            size: WindowSize { width, height },
        }
    }

    pub fn is_valid(self) -> bool {
        WindowSize::validated(self.size.width, self.size.height).is_some()
    }
}

/// A logical edge used by the native window-placement policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapEdge {
    Left,
    Right,
    Top,
    Bottom,
}

/// Splits a work area into two deterministic snap regions.
/// Odd pixels are assigned to the right/bottom region so no pixel is lost.
impl WindowGeometry {
    pub fn snap_region(self, edge: SnapEdge) -> Option<Self> {
        if !self.is_valid() {
            return None;
        }
        let half_width = self.size.width / 2;
        let half_height = self.size.height / 2;
        let right_width = self.size.width - half_width;
        let bottom_height = self.size.height - half_height;
        let geometry = match edge {
            SnapEdge::Left => Self::new(self.x, self.y, half_width, self.size.height),
            SnapEdge::Right => Self::new(
                self.x.checked_add(i32::try_from(half_width).ok()?)?,
                self.y,
                right_width,
                self.size.height,
            ),
            SnapEdge::Top => Self::new(self.x, self.y, self.size.width, half_height),
            SnapEdge::Bottom => Self::new(
                self.x,
                self.y.checked_add(i32::try_from(half_height).ok()?)?,
                self.size.width,
                bottom_height,
            ),
        };
        geometry.is_valid().then_some(geometry)
    }
}
