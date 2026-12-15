// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Output-local wallpaper draw geometry derived from fit calculations; renderer API independent.

use super::{WallpaperLayout, WallpaperPixelRect};

/// Normalized source-image coordinates for one clipped wallpaper draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallpaperUvRect {
    min: [f32; 2],
    max: [f32; 2],
}

impl WallpaperUvRect {
    pub const fn min(self) -> [f32; 2] {
        self.min
    }

    pub const fn max(self) -> [f32; 2] {
        self.max
    }

    /// Encodes min/max UV coordinates in the wallpaper vertex shader ABI order.
    ///
    /// The returned 16 bytes match vec4(min.x, min.y, max.x, max.y).
    pub fn to_push_constant_bytes(self) -> [u8; 16] {
        let values = [self.min[0], self.min[1], self.max[0], self.max[1]];
        let mut bytes = [0_u8; 16];
        for (index, value) in values.into_iter().enumerate() {
            let start = index * 4;
            bytes[start..start + 4].copy_from_slice(&value.to_ne_bytes());
        }
        bytes
    }
}

/// Destination rectangle and source UV range for one physical output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallpaperDrawGeometry {
    destination: WallpaperPixelRect,
    uv: WallpaperUvRect,
}

impl WallpaperDrawGeometry {
    /// Clips the destination to the output and adjusts UVs by the same ratio.
    ///
    /// The viewport is the clipped destination in output-local physical pixels.
    /// Callers must use the returned destination as both viewport and scissor;
    /// this avoids negative scissor offsets while preserving the correct
    /// source crop for Center and any future oversized layout.
    pub fn for_output(
        layout: WallpaperLayout,
        source_width: u32,
        source_height: u32,
        output_width: u32,
        output_height: u32,
    ) -> Option<Self> {
        if source_width == 0 || source_height == 0 {
            return None;
        }

        let source = layout.source();
        let destination = layout.destination();
        let output = WallpaperPixelRect::new(0, 0, output_width, output_height)?;
        let clipped = destination.intersection(output)?;

        let left_fraction = (clipped.x() - destination.x()) as f64 / f64::from(destination.width());
        let top_fraction = (clipped.y() - destination.y()) as f64 / f64::from(destination.height());
        let right_fraction = (clipped.x() + i64::from(clipped.width()) - destination.x()) as f64
            / f64::from(destination.width());
        let bottom_fraction = (clipped.y() + i64::from(clipped.height()) - destination.y()) as f64
            / f64::from(destination.height());

        let source_left = source.x() as f64;
        let source_top = source.y() as f64;
        let source_width_f = f64::from(source.width());
        let source_height_f = f64::from(source.height());

        let uv = WallpaperUvRect {
            min: [
                ((source_left + source_width_f * left_fraction) / f64::from(source_width)) as f32,
                ((source_top + source_height_f * top_fraction) / f64::from(source_height)) as f32,
            ],
            max: [
                ((source_left + source_width_f * right_fraction) / f64::from(source_width)) as f32,
                ((source_top + source_height_f * bottom_fraction) / f64::from(source_height))
                    as f32,
            ],
        };

        Some(Self {
            destination: clipped,
            uv,
        })
    }

    pub const fn destination(self) -> WallpaperPixelRect {
        self.destination
    }

    pub const fn uv(self) -> WallpaperUvRect {
        self.uv
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/wallpaper/draw_geometry_tests.rs"]
mod tests;
