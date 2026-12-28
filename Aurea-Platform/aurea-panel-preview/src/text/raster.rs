// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

use super::{PreviewFontBackend, shaping};

const MAX_PIXEL_SIZE: f32 = 256.0;

pub(crate) fn draw(
    backend: &PreviewFontBackend,
    pixels: &mut [u8],
    size: (usize, usize),
    text: &str,
    origin_x: i32,
    baseline_y: i32,
    pixel_size: f32,
    color: [u8; 3],
) -> Result<(), String> {
    let (width, height) = size;
    let expected = width
        .checked_mul(height)
        .and_then(|value| value.checked_mul(4))
        .ok_or_else(|| "text target dimensions overflow".to_owned())?;
    if width == 0 || height == 0 || pixels.len() != expected {
        return Err("text target buffer does not match its dimensions".to_owned());
    }
    if !pixel_size.is_finite() || !(1.0..=MAX_PIXEL_SIZE).contains(&pixel_size) {
        return Err("text pixel size must be finite and between 1 and 256".to_owned());
    }
    if text.is_empty() {
        return Ok(());
    }

    let glyphs = shaping::shape(backend, text, pixel_size)?;
    for glyph in glyphs {
        let (metrics, coverage) = backend.rasterizer.rasterize_indexed(glyph.id, pixel_size);
        if metrics.width == 0 || metrics.height == 0 {
            continue;
        }
        let left = origin_x as f32 + glyph.x + metrics.xmin as f32;
        let top = baseline_y as f32 - glyph.y - metrics.ymin as f32 - metrics.height as f32;
        blend_mask(
            pixels,
            size,
            &coverage,
            (metrics.width, metrics.height),
            (left.round() as i32, top.round() as i32),
            color,
        );
    }
    Ok(())
}

fn blend_mask(
    pixels: &mut [u8],
    size: (usize, usize),
    coverage: &[u8],
    glyph_size: (usize, usize),
    origin: (i32, i32),
    color: [u8; 3],
) {
    let (target_width, target_height) = size;
    let (glyph_width, glyph_height) = glyph_size;
    for glyph_y in 0..glyph_height {
        let target_y = origin.1 + glyph_y as i32;
        if target_y < 0 || target_y >= target_height as i32 {
            continue;
        }
        for glyph_x in 0..glyph_width {
            let target_x = origin.0 + glyph_x as i32;
            if target_x < 0 || target_x >= target_width as i32 {
                continue;
            }
            let alpha = coverage[glyph_y * glyph_width + glyph_x];
            if alpha == 0 {
                continue;
            }
            let offset = (target_y as usize * target_width + target_x as usize) * 4;
            let source_alpha = u16::from(alpha);
            let inverse = 255_u16 - source_alpha;
            for channel in 0..3 {
                let source = (u16::from(color[channel]) * source_alpha + 127) / 255;
                let destination = u16::from(pixels[offset + channel]);
                pixels[offset + channel] =
                    (source + (destination * inverse + 127) / 255).min(255) as u8;
            }
            let destination_alpha = u16::from(pixels[offset + 3]);
            pixels[offset + 3] =
                (source_alpha + (destination_alpha * inverse + 127) / 255).min(255) as u8;
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/text_raster_tests.rs"]
mod tests;
