// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

use rustybuzz::{Direction, UnicodeBuffer};

use super::PreviewFontBackend;

/// One glyph positioned relative to the run origin and baseline, in pixels.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ShapedGlyph {
    pub(crate) id: u16,
    pub(crate) x: f32,
    pub(crate) y: f32,
}

pub(crate) fn shape(
    backend: &PreviewFontBackend,
    text: &str,
    pixel_size: f32,
) -> Result<Vec<ShapedGlyph>, String> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    if text.len() > 16 * 1024 {
        return Err("preview text exceeds the 16 KiB shaping limit".to_owned());
    }
    let face = rustybuzz::Face::from_slice(
        backend.face.font_data(),
        backend.face.info().face_index,
    )
    .ok_or_else(|| "Rustybuzz could not parse the selected font face".to_owned())?;
    let units_per_em = f32::from(face.units_per_em());
    if units_per_em <= 0.0 {
        return Err("font has an invalid units-per-em value".to_owned());
    }

    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    // Panel preview copy is currently left-to-right UI text. Direction is
    // explicit here; paragraph bidi itemization belongs in the shared text
    // layout path, not in this pixel adapter.
    buffer.set_direction(Direction::LeftToRight);
    let output = rustybuzz::shape(&face, &[], buffer);
    let scale = pixel_size / units_per_em;
    let mut pen_x = 0.0_f32;
    let mut glyphs = Vec::with_capacity(output.len());
    for (info, position) in output.glyph_infos().iter().zip(output.glyph_positions()) {
        glyphs.push(ShapedGlyph {
            id: info.glyph_id as u16,
            x: pen_x + position.x_offset as f32 * scale,
            y: position.y_offset as f32 * scale,
        });
        pen_x += position.x_advance as f32 * scale;
    }
    Ok(glyphs)
}
