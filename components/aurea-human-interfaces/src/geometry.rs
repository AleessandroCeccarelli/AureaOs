// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-independent logical geometry.

/// A logical point in a window or output coordinate space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// A non-negative logical size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

/// A logical rectangle with half-open hit-test bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    pub fn contains(self, point: Point) -> bool {
        if self.size.is_empty() || point.x < self.origin.x || point.y < self.origin.y {
            return false;
        }
        let Ok(width) = i32::try_from(self.size.width) else {
            return false;
        };
        let Ok(height) = i32::try_from(self.size.height) else {
            return false;
        };
        point.x < self.origin.x.saturating_add(width)
            && point.y < self.origin.y.saturating_add(height)
    }

    pub fn inset(self, insets: Insets) -> Self {
        let horizontal = insets.left.saturating_add(insets.right);
        let vertical = insets.top.saturating_add(insets.bottom);
        Self::new(
            self.origin.x.saturating_add(insets.left as i32),
            self.origin.y.saturating_add(insets.top as i32),
            self.size.width.saturating_sub(horizontal),
            self.size.height.saturating_sub(vertical),
        )
    }
}

/// Logical spacing around a rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Insets {
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
    pub left: u32,
}

impl Insets {
    pub const fn all(value: u32) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    pub const fn symmetric(horizontal: u32, vertical: u32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Insets, Point, Rect, Size};

    #[test]
    fn rectangle_uses_half_open_bounds() {
        let rect = Rect::new(10, 20, 30, 40);
        assert!(rect.contains(Point::new(10, 20)));
        assert!(rect.contains(Point::new(39, 59)));
        assert!(!rect.contains(Point::new(40, 59)));
        assert!(!rect.contains(Point::new(39, 60)));
    }

    #[test]
    fn inset_never_underflows_small_rectangles() {
        let rect = Rect::new(0, 0, 4, 3).inset(Insets::all(8));
        assert_eq!(rect.size, Size::new(0, 0));
        assert!(!rect.contains(Point::default()));
    }
}
