// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Maps absolute touchscreen coordinates through an output orientation.

use smithay::utils::Transform;

/// Converts output-local coordinates into the oriented logical output space.
pub fn transform_touch_coordinates(
    transform: Transform,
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

    // libinput's transformed coordinates address pixel positions in
    // [0, extent - 1]. Normalize and denormalize against that same range so
    // quarter-turn rotations do not introduce a one-pixel edge offset.
    let max_x = (width - 1.0).max(0.0);
    let max_y = (height - 1.0).max(0.0);
    let u = if max_x == 0.0 {
        0.0
    } else {
        (x / max_x).clamp(0.0, 1.0)
    };
    let v = if max_y == 0.0 {
        0.0
    } else {
        (y / max_y).clamp(0.0, 1.0)
    };
    let (u, v) = match transform {
        Transform::Normal => (u, v),
        Transform::_90 => (1.0 - v, u),
        Transform::_180 => (1.0 - u, 1.0 - v),
        Transform::_270 => (v, 1.0 - u),
        Transform::Flipped => (1.0 - u, v),
        Transform::Flipped90 => (v, u),
        Transform::Flipped180 => (u, 1.0 - v),
        Transform::Flipped270 => (1.0 - v, 1.0 - u),
    };

    let swaps_dimensions = matches!(
        transform,
        Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270
    );
    let (target_width, target_height) = if swaps_dimensions {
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

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/touchscreen_transform_tests.rs"]
mod tests;
