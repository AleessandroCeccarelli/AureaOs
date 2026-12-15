// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure pointer-coordinate constraints derived from the enabled output layout.

use smithay::utils::{Logical, Point};

/// One enabled output rectangle in global logical compositor coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct OutputGeometry {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl OutputGeometry {
    /// Creates a logical output rectangle.
    ///
    /// Empty, negative, or non-finite dimensions are rejected.
    pub(super) fn new(x: f64, y: f64, width: f64, height: f64) -> Option<Self> {
        if !x.is_finite()
            || !y.is_finite()
            || !width.is_finite()
            || !height.is_finite()
            || width < 1.0
            || height < 1.0
            || !(x + width - 1.0).is_finite()
            || !(y + height - 1.0).is_finite()
        {
            return None;
        }

        Some(Self {
            x,
            y,
            width,
            height,
        })
    }

    fn clamp(self, point: Point<f64, Logical>) -> Point<f64, Logical> {
        Point::from((
            point.x.clamp(self.x, self.x + self.width - 1.0),
            point.y.clamp(self.y, self.y + self.height - 1.0),
        ))
    }

    fn contains(self, point: Point<f64, Logical>) -> bool {
        point.x >= self.x
            && point.y >= self.y
            && point.x < self.x + self.width
            && point.y < self.y + self.height
    }
}

/// Keeps a pointer inside the enabled desktop outputs.
///
/// If the requested location falls into a gap between monitors, the nearest
/// valid point on any output is selected. Returns None when no output is active.
pub(super) fn constrain_to_outputs(
    point: Point<f64, Logical>,
    outputs: impl IntoIterator<Item = OutputGeometry>,
) -> Option<Point<f64, Logical>> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return None;
    }

    let mut nearest: Option<(Point<f64, Logical>, f64)> = None;

    for output in outputs {
        if output.contains(point) {
            return Some(point);
        }

        let candidate = output.clamp(point);
        let distance = distance_squared(candidate, point);

        if nearest.is_none_or(|(_, best_distance)| distance < best_distance) {
            nearest = Some((candidate, distance));
        }
    }

    nearest.map(|(location, _)| location)
}

fn distance_squared(left: Point<f64, Logical>, right: Point<f64, Logical>) -> f64 {
    let dx = left.x - right.x;
    let dy = left.y - right.y;
    dx.mul_add(dx, dy * dy)
}

#[cfg(test)]
#[path = "../../tests/unit/compositor/pointer_bounds_tests.rs"]
mod tests;
