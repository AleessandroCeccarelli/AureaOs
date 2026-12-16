// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! HarfRust shaping of a text segment with one face.

use harfrust::{Buffer, Direction, ShapeOptions, ShaperFont};

use super::face::Face;
use crate::TextDirection;

/// One glyph returned by shaping, in font design units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ShapedGlyph {
    pub glyph_id: u32,
    /// UTF-8 byte offset of the cluster in the shaped text.
    pub cluster: usize,
    pub x_advance: i32,
    pub x_offset: i32,
    pub y_offset: i32,
}

impl ShapedGlyph {
    /// Glyph 0 is `.notdef`: the face has no glyph for this cluster.
    pub(super) fn is_missing(&self) -> bool {
        self.glyph_id == 0
    }
}

pub(super) fn units_per_em(face: &Face) -> u16 {
    face.shaper_font().units_per_em()
}

pub(super) fn shape(face: &Face, text: &str, direction: TextDirection) -> Option<Vec<ShapedGlyph>> {
    if text.is_empty() {
        return Some(Vec::new());
    }
    let shaper_font = ShaperFont::new(face.shaper_font());
    let mut buffer = Buffer::new();
    buffer.push_str(text);
    match direction {
        TextDirection::Auto => {}
        TextDirection::LeftToRight => buffer.set_direction(Direction::LeftToRight),
        TextDirection::RightToLeft => buffer.set_direction(Direction::RightToLeft),
    }
    buffer.guess_segment_properties();
    harfrust::shape(&shaper_font, &mut buffer, ShapeOptions::new()).ok()?;
    let glyphs = buffer
        .glyph_infos()
        .iter()
        .zip(buffer.glyph_positions())
        .map(|(info, position)| ShapedGlyph {
            glyph_id: info.glyph_id,
            cluster: info.cluster as usize,
            x_advance: position.x_advance,
            x_offset: position.x_offset,
            y_offset: position.y_offset,
        })
        .collect();
    Some(glyphs)
}
