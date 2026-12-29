// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The pointer position and the area it may move in.

/// The pointer in compositor coordinates. It never leaves the area it was
/// given; until an area is set it cannot move at all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerPosition {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Default for PointerPosition {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        }
    }
}

impl PointerPosition {
    /// Sets the area, `width` by `height` from the origin, and puts the
    /// pointer back inside it. The first area centres the pointer.
    pub fn set_area(&mut self, width: u32, height: u32) {
        let first = self.width == 0.0 && self.height == 0.0;
        self.width = f64::from(width);
        self.height = f64::from(height);
        if first {
            self.x = self.width / 2.0;
            self.y = self.height / 2.0;
        }
        self.clamp();
    }

    /// Moves by a relative amount. Non-finite deltas are ignored.
    pub fn move_by(&mut self, dx: f64, dy: f64) {
        if dx.is_finite() && dy.is_finite() {
            self.x += dx;
            self.y += dy;
            self.clamp();
        }
    }

    pub fn x(&self) -> f64 {
        self.x
    }

    pub fn y(&self) -> f64 {
        self.y
    }

    fn clamp(&mut self) {
        // The last addressable pixel, so the pointer is always over the area.
        self.x = self.x.clamp(0.0, (self.width - 1.0).max(0.0));
        self.y = self.y.clamp(0.0, (self.height - 1.0).max(0.0));
    }
}
