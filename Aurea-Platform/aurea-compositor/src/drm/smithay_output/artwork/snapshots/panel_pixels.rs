// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resolution-independent pixel helpers for the modal panel rasters.
//!
//! Panels are laid out in a fixed *reference space* (256 x 160 for the compact
//! panels, 960 x 600 for System Settings). Callers keep drawing in reference
//! coordinates; the raster itself may be allocated `scale` times larger in each
//! direction, and every helper here multiplies the coordinates it receives.
//! The scale is recovered from the buffer length, so call sites do not change
//! when a panel moves to a denser raster.

/// Reference sizes `(width, height)` of the panel rasters.
const REFERENCE_SPACES: [(usize, usize); 2] = [(256, 160), (960, 600)];
/// Densest supported raster, in pixels per reference unit.
pub(crate) const MAX_PANEL_SCALE: usize = 8;

/// Reference width and integer scale of the raster that holds `len` bytes.
///
/// An unknown length is treated as the compact 256-wide reference at 1x, which
/// is how these helpers behaved before panels had a density.
fn raster_layout(len: usize) -> (usize, usize) {
    for scale in 1..=MAX_PANEL_SCALE {
        for (width, height) in REFERENCE_SPACES {
            if len == width * height * scale * scale * 4 {
                return (width, scale);
            }
        }
    }
    (256, 1)
}

/// Bytes needed for a panel raster of the given reference size and scale.
pub(crate) fn panel_buffer_len(width: usize, height: usize, scale: usize) -> usize {
    width * height * scale * scale * 4
}

/// Fills a rounded rectangle given in reference units, replacing the pixels
/// with `color`. Corner pixels carry fractional coverage.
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
    let (reference_width, scale) = raster_layout(pixels.len());
    let stride = reference_width * scale;
    let radius = radius.min((right - left) / 2).min((bottom - top) / 2);
    let (l, t, r, b) = (left * scale, top * scale, right * scale, bottom * scale);
    let radius = (radius * scale) as f32;
    for y in t..b {
        for x in l..r {
            let cx = if (x as f32 + 0.5) < l as f32 + radius {
                l as f32 + radius
            } else if (x as f32 + 0.5) > r as f32 - radius {
                r as f32 - radius
            } else {
                x as f32 + 0.5
            };
            let cy = if (y as f32 + 0.5) < t as f32 + radius {
                t as f32 + radius
            } else if (y as f32 + 0.5) > b as f32 - radius {
                b as f32 - radius
            } else {
                y as f32 + 0.5
            };
            let distance = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let coverage = (radius - distance + 0.5).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }
            let offset = (y * stride + x) * 4;
            let Some(target) = pixels.get_mut(offset..offset + 4) else {
                continue;
            };
            if coverage >= 1.0 {
                target.copy_from_slice(&color);
            } else {
                for (channel, value) in target.iter_mut().zip(color) {
                    *channel = (f32::from(value) * coverage).round() as u8;
                }
            }
        }
    }
}

/// Fills a rectangle given in reference units.
pub(crate) fn fill_panel_rect(
    pixels: &mut [u8],
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    color: [u8; 4],
) {
    let (reference_width, scale) = raster_layout(pixels.len());
    let stride = reference_width * scale;
    for y in top * scale..bottom * scale {
        for x in left * scale..right * scale {
            let offset = (y * stride + x) * 4;
            if let Some(target) = pixels.get_mut(offset..offset + 4) {
                target.copy_from_slice(&color);
            }
        }
    }
}

/// Draws a line of text at reference coordinates and reference pixel size.
///
/// Same signature as the compositor text rasterizer; the raster scale comes
/// from the buffer length and the reference `width`/`height`.
pub(crate) fn draw_panel_text(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    text: &str,
    x: i32,
    baseline: i32,
    size: f32,
    color: [u8; 3],
) -> Result<(), String> {
    let reference = width * height * 4;
    let scale = if reference == 0 || pixels.len() % reference != 0 {
        1
    } else {
        let ratio = pixels.len() / reference;
        (1..=MAX_PANEL_SCALE)
            .find(|scale| scale * scale == ratio)
            .unwrap_or(1)
    };
    let factor = scale as f32;
    crate::render::text::draw_ui_text(
        pixels,
        width * scale,
        height * scale,
        text,
        (x as f32 * factor).round() as i32,
        (baseline as f32 * factor).round() as i32,
        size * factor,
        color,
    )
}
