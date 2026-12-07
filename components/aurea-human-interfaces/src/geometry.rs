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
    fn rectangle_uses_half_open_right_and_bottom_edges() {
        let rect = Rect::new(10, 20, 30, 40);
        assert!(rect.contains(Point::new(10, 20)));
        assert!(rect.contains(Point::new(39, 59)));
        assert!(!rect.contains(Point::new(40, 59)));
        assert!(!rect.contains(Point::new(39, 60)));
    }

    #[test]
    fn rectangle_rejects_points_before_negative_or_positive_origin() {
        let rect = Rect::new(-20, -10, 10, 10);
        assert!(rect.contains(Point::new(-20, -10)));
        assert!(rect.contains(Point::new(-11, -1)));
        assert!(!rect.contains(Point::new(-21, -10)));
        assert!(!rect.contains(Point::new(-20, -11)));
    }

    #[test]
    fn zero_width_or_height_rectangles_never_contain_points() {
        assert!(!Rect::new(0, 0, 0, 10).contains(Point::new(0, 0)));
        assert!(!Rect::new(0, 0, 10, 0).contains(Point::new(0, 0)));
        assert!(!Rect::new(0, 0, 0, 0).contains(Point::new(0, 0)));
    }

    #[test]
    fn rectangle_safely_rejects_dimensions_not_representable_as_i32() {
        let rect = Rect::new(0, 0, u32::MAX, 10);
        assert!(!rect.contains(Point::new(1, 1)));
    }

    #[test]
    fn rectangle_saturates_endpoint_addition_at_integer_limits() {
        let rect = Rect::new(i32::MAX - 2, i32::MAX - 2, 10, 10);
        assert!(rect.contains(Point::new(i32::MAX - 1, i32::MAX - 1)));
        assert!(!rect.contains(Point::new(i32::MAX, i32::MAX)));
    }

    #[test]
    fn inset_moves_origin_and_reduces_size() {
        let rect = Rect::new(10, 20, 100, 80).inset(Insets {
            top: 5,
            right: 7,
            bottom: 11,
            left: 13,
        });
        assert_eq!(rect, Rect::new(23, 25, 80, 64));
    }

    #[test]
    fn excessive_insets_saturate_size_to_zero() {
        let rect = Rect::new(10, 20, 8, 6).inset(Insets::all(100));
        assert_eq!(rect.origin, Point::new(110, 120));
        assert_eq!(rect.size, Size::new(0, 0));
        assert!(!rect.contains(Point::new(110, 120)));
    }

    #[test]
    fn inset_origin_addition_saturates_instead_of_overflowing() {
        let rect = Rect::new(i32::MAX - 1, i32::MAX - 1, 10, 10)
            .inset(Insets::all(10));
        assert_eq!(rect.origin, Point::new(i32::MAX, i32::MAX));
    }

    #[test]
    fn symmetric_and_uniform_insets_preserve_requested_axes() {
        assert_eq!(
            Insets::symmetric(8, 12),
            Insets {
                top: 12,
                right: 8,
                bottom: 12,
                left: 8,
            }
        );
        assert_eq!(
            Insets::all(5),
            Insets {
                top: 5,
                right: 5,
                bottom: 5,
                left: 5,
            }
        );
    }

    #[test]
    fn size_empty_means_either_dimension_is_zero() {
        assert!(Size::new(0, 1).is_empty());
        assert!(Size::new(1, 0).is_empty());
        assert!(Size::new(0, 0).is_empty());
        assert!(!Size::new(1, 1).is_empty());
    }
}
