// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! OpenType-shaped glyph rasterization for compositor-owned UI artwork.
//!
//! Font discovery/loading lives in the sibling font_set module so drawing a
//! label never performs filesystem I/O. Fallback is selected per Unicode
//! grapheme cluster so combining marks are not split across font faces.
//! Rustybuzz shapes contiguous runs; fontdue rasterizes the resulting glyph IDs.
//!
//! This renderer currently lays out left-to-right runs. Full paragraph
//! bidirectional reordering, line breaking and CJK font coverage remain
//! responsibilities for a later text-layout layer.

mod font_set;

use std::ops::Range;

use font_set::shared_font_set;
use unicode_segmentation::UnicodeSegmentation;

fn font_runs(
    text: &str,
    mut face_index_for: impl FnMut(&str) -> usize,
) -> Vec<(usize, Range<usize>)> {
    let mut runs = Vec::new();
    let mut current: Option<(usize, usize, usize)> = None;

    for (byte_index, grapheme) in text.grapheme_indices(true) {
        let end = byte_index + grapheme.len();
        let face_index = face_index_for(grapheme);
        match current {
            Some((current_face, start, _)) if current_face == face_index => {
                current = Some((current_face, start, end));
            }
            Some((current_face, start, previous_end)) => {
                runs.push((current_face, start..previous_end));
                current = Some((face_index, byte_index, end));
            }
            None => {
                current = Some((face_index, byte_index, end));
            }
        }
    }

    if let Some((face_index, start, end)) = current {
        runs.push((face_index, start..end));
    }

    runs
}

fn blend_glyph(
    pixels: &mut [u8],
    canvas_width: usize,
    canvas_height: usize,
    metrics: &fontdue::Metrics,
    coverage: &[u8],
    left: i32,
    baseline: i32,
    color: [u8; 3],
) {
    let glyph_top = baseline
        .saturating_sub(metrics.ymin)
        .saturating_sub(metrics.height as i32);

    for row in 0..metrics.height {
        let target_y = glyph_top.saturating_add(row as i32);
        if !(0..canvas_height as i32).contains(&target_y) {
            continue;
        }
        for column in 0..metrics.width {
            let target_x = left.saturating_add(column as i32);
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
}

/// Rasterizes shaped left-to-right text into an existing transparent RGBA canvas.
///
/// Each contiguous run is shaped with the first installed AureaOS face
/// containing its characters. OpenType substitutions, kerning, advances and
/// glyph positioning are applied before fontdue rasterizes the glyph IDs.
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
    if text.is_empty() {
        return Ok(());
    }

    let fonts = shared_font_set()?;
    let runs = font_runs(text, |grapheme| fonts.face_index_for_grapheme(grapheme));
    let mut pen_x = origin_x as f32;

    for (face_index, byte_range) in runs {
        let font = fonts.face(face_index);
        let face = font.shaping_face()?;
        let units_per_em = face.units_per_em();
        if units_per_em <= 0 {
            return Err("Font has an invalid units-per-em value".to_owned());
        }
        let scale = pixel_size / units_per_em as f32;

        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(&text[byte_range]);
        buffer.set_direction(rustybuzz::Direction::LeftToRight);
        buffer.guess_segment_properties();
        let shaped = rustybuzz::shape(&face, &[], buffer);

        for (glyph_info, glyph_position) in shaped
            .glyph_infos()
            .iter()
            .zip(shaped.glyph_positions())
        {
            let glyph_index = u16::try_from(glyph_info.glyph_id)
                .map_err(|_| "Shaper returned a glyph index outside font bounds".to_owned())?;
            let (metrics, coverage) = font
                .rasterizer()
                .rasterize_indexed(glyph_index, pixel_size);

            let glyph_left = (pen_x + glyph_position.x_offset as f32 * scale).round() as i32
                + metrics.xmin;
            let glyph_baseline =
                baseline_y - (glyph_position.y_offset as f32 * scale).round() as i32;
            blend_glyph(
                pixels,
                canvas_width,
                canvas_height,
                &metrics,
                &coverage,
                glyph_left,
                glyph_baseline,
                color,
            );

            pen_x += glyph_position.x_advance as f32 * scale;
            if !pen_x.is_finite() {
                return Err("Shaped text advance is not finite".to_owned());
            }
            if pen_x >= canvas_width as f32 {
                break;
            }
        }

        if pen_x >= canvas_width as f32 {
            break;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn font_runs_keep_combining_sequences_together_and_group_fallback_faces() {
        let text = "Ae\u{301}漢B";
        let runs = super::font_runs(text, |grapheme| {
            if grapheme == "漢" { 1 } else { 0 }
        });

        assert_eq!(runs, vec![(0, 0..4), (1, 4..7), (0, 7..8)]);
        for (_, range) in runs {
            assert!(text.is_char_boundary(range.start));
            assert!(text.is_char_boundary(range.end));
        }
    }

    #[test]
    fn empty_text_does_not_require_font_loading() {
        let mut pixels = vec![0; 4];
        assert!(super::draw_ui_text(&mut pixels, 1, 1, "", 0, 1, 12.0, [0; 3]).is_ok());
    }

    #[test]
    fn invalid_canvas_and_size_are_rejected_before_font_loading() {
        let mut pixels = vec![0; 4];
        assert!(super::draw_ui_text(&mut pixels, 0, 1, "A", 0, 1, 12.0, [0; 3]).is_err());
        assert!(super::draw_ui_text(&mut pixels, 1, 1, "A", 0, 1, f32::NAN, [0; 3]).is_err());
    }
}
