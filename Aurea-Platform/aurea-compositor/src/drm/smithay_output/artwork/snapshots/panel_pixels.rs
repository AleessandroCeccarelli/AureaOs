// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pixel fills for the 256 x 160 reference-space panel rasters.
//!
//! Kept free of renderer and Smithay types so the panel preview tool can load
//! this file unchanged.

/// Fills a rounded rectangle in a 256-pixel-wide Quick Settings / panel raster,
/// replacing the pixels with `color`.
pub(crate) fn fill_rounded_panel_rect(
    pixels: &mut [u8],
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    radius: usize,
    color: [u8; 4],
) {
    if left >= right || top >= bottom {
        return;
    }
    let radius = radius.min((right - left) / 2).min((bottom - top) / 2);
    let radius_squared = (radius * radius) as i64;
    for y in top..bottom {
        for x in left..right {
            let nearest_x = if x < left + radius {
                left + radius
            } else if x >= right - radius {
                right - radius - 1
            } else {
                x
            };
            let nearest_y = if y < top + radius {
                top + radius
            } else if y >= bottom - radius {
                bottom - radius - 1
            } else {
                y
            };
            let dx = x as i64 - nearest_x as i64;
            let dy = y as i64 - nearest_y as i64;
            if dx * dx + dy * dy > radius_squared {
                continue;
            }
            let offset = (y * 256 + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&color);
        }
    }
}

pub(crate) fn fill_panel_rect(
    pixels: &mut [u8],
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    color: [u8; 4],
) {
    for y in top..bottom {
        for x in left..right {
            let offset = (y * 256 + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&color);
        }
    }
}
