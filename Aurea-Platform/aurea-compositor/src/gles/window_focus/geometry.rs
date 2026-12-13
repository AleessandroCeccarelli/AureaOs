// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure geometry and raster generation for the focused-window outline.

use aurea_desktop_api::window_style::metrics;

pub(super) const FOCUS_BORDER_LOGICAL: i32 = metrics::FOCUS_BORDER_WIDTH as i32;
pub(super) const FOCUS_CORNER_LOGICAL: i32 = metrics::FOCUS_CORNER_RADIUS as i32;
const CORNER_TEXTURE_SIZE: usize = 32;

/// One corner orientation in the focused-window outline texture.
#[derive(Clone, Copy)]
pub(super) enum FocusCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl FocusCorner {
    pub(super) const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];

    fn center(self) -> (f32, f32) {
        let edge = CORNER_TEXTURE_SIZE as f32;
        match self {
            Self::TopLeft => (edge, edge),
            Self::TopRight => (0.0, edge),
            Self::BottomLeft => (edge, 0.0),
            Self::BottomRight => (0.0, 0.0),
        }
    }
}

/// Rasterizes one antialiased rounded corner using premultiplied RGBA.
pub(super) fn corner_pixels(
    color: [u8; 3],
    thickness: f32,
    corner: FocusCorner,
) -> Vec<u8> {
    let (center_x, center_y) = corner.center();
    let radius = CORNER_TEXTURE_SIZE as f32;
    let mut pixels = vec![0_u8; CORNER_TEXTURE_SIZE * CORNER_TEXTURE_SIZE * 4];
    for y in 0..CORNER_TEXTURE_SIZE {
        for x in 0..CORNER_TEXTURE_SIZE {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let distance = ((px - center_x).powi(2) + (py - center_y).powi(2)).sqrt();
            let coverage = (thickness * 0.5 + 0.5 - (distance - radius).abs())
                .clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }
            let alpha = (coverage * 255.0).round() as u8;
            let offset = (y * CORNER_TEXTURE_SIZE + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[
                (u16::from(color[0]) * u16::from(alpha) / 255) as u8,
                (u16::from(color[1]) * u16::from(alpha) / 255) as u8,
                (u16::from(color[2]) * u16::from(alpha) / 255) as u8,
                alpha,
            ]);
        }
    }
    pixels
}

/// Dimensions of the source corner texture; the manager scales it to output DPI.
pub(super) const fn corner_texture_size() -> i32 {
    CORNER_TEXTURE_SIZE as i32
}
