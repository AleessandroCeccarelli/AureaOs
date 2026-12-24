// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Maps absolute touchscreen coordinates through an AureaOS output orientation.

use crate::output::OutputTransform;

/// Converts output-local coordinates into the oriented logical output space.
///
/// All coordinate policy is expressed with AureaOS-owned geometry. The
/// Smithay adapter below exists only for callers not yet migrated.
pub fn transform_touch_coordinates_native(
    transform: OutputTransform,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Option<(f64, f64)> {
    if !x.is_finite()
        || !y.is_finite()
        || !width.is_finite()
        || !height.is_finite()
        || width <= 0.0
        || height <= 0.0
    {
        return None;
    }

    // Pixel coordinates address [0, extent - 1]. Normalize and denormalize
    // against that same range to avoid one-pixel drift after quarter turns.
    let max_x = (width - 1.0).max(0.0);
    let max_y = (height - 1.0).max(0.0);
    let u = if max_x == 0.0 { 0.0 } else { (x / max_x).clamp(0.0, 1.0) };
    let v = if max_y == 0.0 { 0.0 } else { (y / max_y).clamp(0.0, 1.0) };
    let (u, v) = transform.map_unit(u, v);

    let (target_width, target_height) = if transform.swaps_dimensions() {
        (height, width)
    } else {
        (width, height)
    };
    let target_max_x = (target_width - 1.0).max(0.0);
    let target_max_y = (target_height - 1.0).max(0.0);

    Some((
        (u * target_max_x).clamp(0.0, target_max_x),
        (v * target_max_y).clamp(0.0, target_max_y),
    ))
}

/// Transitional adapter for the existing Smithay input path.
///
/// New AureaOS services must call the native transform function.
pub fn transform_touch_coordinates(
    transform: smithay::utils::Transform,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Option<(f64, f64)> {
    let transform = match transform {
        smithay::utils::Transform::Normal => OutputTransform::Normal,
        smithay::utils::Transform::_90 => OutputTransform::Rotate90,
        smithay::utils::Transform::_180 => OutputTransform::Rotate180,
        smithay::utils::Transform::_270 => OutputTransform::Rotate270,
        smithay::utils::Transform::Flipped => OutputTransform::Flipped,
        smithay::utils::Transform::Flipped90 => OutputTransform::Flipped90,
        smithay::utils::Transform::Flipped180 => OutputTransform::Flipped180,
        smithay::utils::Transform::Flipped270 => OutputTransform::Flipped270,
    };

    transform_touch_coordinates_native(transform, x, y, width, height)
}

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/touchscreen_transform_tests.rs"]
mod tests;
