// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Logical desktop rectangle used by scene nodes.

/// A rectangle in compositor-global logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SceneRect {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

impl SceneRect {
    pub const MAX_EXTENT: u32 = 16_384;

    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 || width > Self::MAX_EXTENT || height > Self::MAX_EXTENT {
            return None;
        }
        if x as i64 + width as i64 > i32::MAX as i64 || y as i64 + height as i64 > i32::MAX as i64 {
            return None;
        }
        Some(Self {
            x,
            y,
            width,
            height,
        })
    }

    pub const fn x(self) -> i32 {
        self.x
    }

    pub const fn y(self) -> i32 {
        self.y
    }

    pub const fn width(self) -> u32 {
        self.width
    }

    pub const fn height(self) -> u32 {
        self.height
    }
}
