// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Places one rasterized icon on ARGB8888 pixels.

use super::canvas::Canvas;
use super::icon_raster::IconCache;
use super::icon_source::ChromeIcon;
use crate::Color;

/// Draw `icon` of `size` logical pixels with its top-left corner at (`x`, `y`)
/// (logical), rasterized at the canvas scale.
pub fn draw_icon(
    canvas: &mut Canvas<'_>,
    cache: &mut IconCache,
    icon: ChromeIcon,
    size: u32,
    (x, y): (u32, u32),
    tint: Color,
) {
    let k = canvas.scale;
    let (x, y, size) = (x * k, y * k, size * k);
    let Some(raster) = cache.get(icon, size) else {
        return;
    };
    for row in 0..size {
        for column in 0..size {
            let source = ((row * size + column) * 4) as usize;
            let pixel = &raster[source..source + 4];
            let alpha = u32::from(pixel[3]);
            if icon.is_tinted() {
                canvas.blend(x + column, y + row, tint, alpha);
            } else if alpha > 0 {
                // Premultiplied source: un-premultiply to blend with coverage.
                let un = |value: u8| (u32::from(value) * 255 / alpha).min(255) as u8;
                canvas.blend(
                    x + column,
                    y + row,
                    Color::rgb(un(pixel[0]), un(pixel[1]), un(pixel[2])),
                    alpha,
                );
            }
        }
    }
}
