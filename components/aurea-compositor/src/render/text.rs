// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Deterministic glyph rasterization for compositor-owned UI artwork.
//!
//! Font discovery/loading lives in the sibling font_set module so drawing a
//! label never performs filesystem I/O. This is still a simple character-run
//! renderer: it does not perform shaping, bidirectional layout or CJK layout.

mod font_set;

use font_set::shared_font_set;

/// Recognizes the Unicode combining-mark blocks needed by decomposed Latin
/// accents and the common combining diacritical extensions.
fn is_combining_mark(character: char) -> bool {
    matches!(
        character as u32,
        0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F
    )
}

/// Rasterizes a simple left-to-right text run into an existing transparent RGBA canvas.
///
/// Each character uses the first installed AureaOS face containing its glyph.
/// The current fallback chain covers the UI face, monochrome symbols and math;
/// missing glyphs fall back to the primary face's replacement glyph.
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

    let fonts = shared_font_set()?;
    let mut pen_x = origin_x;
    let mut previous: Option<(char, &fontdue::Font)> = None;
    let mut previous_base: Option<(i32, i32)> = None;
    for character in text.chars() {
        let font = fonts.face_for(character);
        let combining = is_combining_mark(character);

        // Apply legacy kerning only between spacing characters from the same
        // face. Combining marks are positioned over their base and never kerned.
        if !combining {
            if let Some((previous_character, previous_font)) = previous {
                if std::ptr::eq(previous_font, font) {
                    if let Some(kerning) =
                        font.horizontal_kern(previous_character, character, pixel_size)
                    {
                        pen_x = pen_x.saturating_add(kerning.round() as i32);
                    }
                }
            }
        }

        let (metrics, coverage) = font.rasterize(character, pixel_size);
        let (glyph_left, glyph_baseline) = if combining {
            if let Some((base_left, base_advance)) = previous_base {
                let centered = base_left
                    .saturating_add((base_advance - metrics.width as i32) / 2)
                    .saturating_add(metrics.xmin);
                (
                    centered,
                    baseline_y.saturating_sub((pixel_size * 0.35).round() as i32),
                )
            } else {
                (pen_x.saturating_add(metrics.xmin), baseline_y)
            }
        } else {
            (pen_x.saturating_add(metrics.xmin), baseline_y)
        };
        let glyph_top = glyph_baseline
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

        if combining {
            // Keep the base glyph's advance so decomposed accents do not add
            // artificial whitespace to the following character.
            previous = None;
        } else {
            let advance = metrics.advance_width.round() as i32;
            previous_base = Some((pen_x, advance));
            pen_x = pen_x.saturating_add(advance);
            previous = Some((character, font));
        }
        if pen_x >= canvas_width as i32 {
            break;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn recognizes_common_combining_diacritical_marks() {
        for character in ['\\u{0301}', '\\u{0308}', '\\u{0327}', '\\u{1AB0}', '\\u{1DC0}'] {
            assert!(super::is_combining_mark(character));
        }
        for character in ['A', 'é', 'ñ', 'ç'] {
            assert!(!super::is_combining_mark(character));
        }
    }

    #[test]
    fn invalid_canvas_and_size_are_rejected_before_font_loading() {
        let mut pixels = vec![0; 4];
        assert!(super::draw_ui_text(&mut pixels, 0, 1, "A", 0, 1, 12.0, [0; 3]).is_err());
        assert!(super::draw_ui_text(&mut pixels, 1, 1, "A", 0, 1, f32::NAN, [0; 3]).is_err());
    }
}
