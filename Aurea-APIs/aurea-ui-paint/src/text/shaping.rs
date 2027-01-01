// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use harfrust::{Buffer, ShapeOptions, ShaperFont};

pub(super) struct Shaped {
    pub(super) glyph_id: u32,
    pub(super) x_advance: i32,
    pub(super) x_offset: i32,
}

/// Shapes a complete text run with HarfRust.
pub(super) fn shape(font: &harfrust::Font, text: &str) -> Vec<Shaped> {
    if text.is_empty() {
        return Vec::new();
    }
    let shaper_font = ShaperFont::new(font);
    let mut buffer = Buffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    if harfrust::shape(&shaper_font, &mut buffer, ShapeOptions::new()).is_err() {
        return Vec::new();
    }
    buffer
        .glyph_infos()
        .iter()
        .zip(buffer.glyph_positions())
        .map(|(info, position)| Shaped {
            glyph_id: info.glyph_id,
            x_advance: position.x_advance,
            x_offset: position.x_offset,
        })
        .collect()
}
