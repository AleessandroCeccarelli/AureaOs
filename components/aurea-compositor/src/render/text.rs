// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Small, deterministic glyph rasterization for compositor-owned UI artwork.
//!
//! The font files are supplied by AureaOS Human Interfaces and installed into
//! the image at a stable path. Fedora provides the system/runtime foundation;
//! it does not choose the typeface used by this renderer.

use std::{fs, path::Path};

use fontdue::{Font, FontSettings};

const UI_FONT_PATH: &str = "/usr/share/fonts/aureaos/noto-sans/NotoSans-Variable.ttf";

/// Rasterizes one left-to-right text run into an existing transparent RGBA canvas.
///
/// This deliberately handles simple UI labels only. Full Unicode shaping,
/// bidirectional layout, fallback runs and emoji presentation belong to the
/// future shared text-layout service; this function never pretends to provide
/// those capabilities.
pub(crate) fn draw_ui_text(
    pixels: &mut [u8],
    canvas_width: usize,
    canvas_height: usize,
    text: &str,
    origin_x: i32,
    baseline_y: i32,
    pixel_size: f32,
    color: [u8; 3],
) -> Result<(), String> {
    let expected_len = canvas_width
        .checked_mul(canvas_height)
        .and_then(|area| area.checked_mul(4))
        .ok_or_else(|| "Text canvas dimensions overflow".to_owned())?;
    if canvas_width == 0 || canvas_height == 0 || pixels.len() != expected_len {
        return Err("Text canvas has invalid RGBA dimensions".to_owned());
    }
    if !pixel_size.is_finite() || !(1.0..=256.0).contains(&pixel_size) {
        return Err("Text size is outside the supported range".to_owned());
    }

    let font_data = fs::read(Path::new(UI_FONT_PATH))
        .map_err(|error| format!("Unable to read AureaOS UI font: {error}"))?;
    let font = Font::from_bytes(font_data, FontSettings::default())
        .map_err(|error| format!("Unable to parse AureaOS UI font: {error:?}"))?;

    let mut pen_x = origin_x;
    for character in text.chars() {
        let (metrics, coverage) = font.rasterize(character, pixel_size);
        let glyph_left = pen_x.saturating_add(metrics.xmin);
        let glyph_top = baseline_y
            .saturating_sub(metrics.ymin)
            .saturating_sub(metrics.height as i32);

        for row in 0..metrics.height {
            let target_y = glyph_top.saturating_add(row as i32);
            if !(0..canvas_height as i32).contains(&target_y) {
                continue;
            }
            for column in 0..metrics.width {
                let target_x = glyph_left.saturating_add(column as i32);
                if !(0..canvas_width as i32).contains(&target_x) {
                    continue;
                }

                let alpha = coverage[row * metrics.width + column];
                if alpha == 0 {
                    continue;
                }
                let offset = (target_y as usize * canvas_width + target_x as usize) * 4;
                let source_alpha = u16::from(alpha);
                let inverse_alpha = 255_u16 - source_alpha;
                for channel in 0..3 {
                    let source = u16::from(color[channel]) * source_alpha / 255;
                    let destination = u16::from(pixels[offset + channel]);
                    pixels[offset + channel] =
                        (source + destination * inverse_alpha / 255).min(255) as u8;
                }
                let destination_alpha = u16::from(pixels[offset + 3]);
                pixels[offset + 3] =
                    (source_alpha + destination_alpha * inverse_alpha / 255).min(255) as u8;
            }
        }

        pen_x = pen_x.saturating_add(metrics.advance_width.round() as i32);
        if pen_x >= canvas_width as i32 {
            break;
        }
    }

    Ok(())
}
