// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::Arc;

use unicode_segmentation::UnicodeSegmentation;

use crate::{Canvas, Color, TextError};

use super::{cache::GlyphCache, metrics, raster, shaping};

const MIN_SIZE: f32 = 1.0;
const MAX_SIZE: f32 = 512.0;

/// One immutable font face at a logical size, coordinated by the text manager.
/// Shaping, metrics, glyph caching and rasterization are separate modules.
pub struct TextFace {
    data: Arc<Vec<u8>>,
    index: u32,
    shaper_font: harfrust::Font,
    units_per_em: f32,
    size: f32,
    scale: u32,
    glyphs: GlyphCache,
}

impl TextFace {
    /// Creates a renderer face from an immutable shared catalog handle.
    pub(super) fn from_handle(
        handle: &aurea_font_services::FontFaceHandle,
        size: f32,
    ) -> Result<Self, TextError> {
        Self::from_bytes(
            handle.font_data().to_vec(),
            handle.info().face_index,
            size,
        )
    }

    /// Loads and validates one face from AureaOS-owned font bytes.
    pub fn from_bytes(data: Vec<u8>, index: u32, size: f32) -> Result<Self, TextError> {
        if !size.is_finite() || !(MIN_SIZE..=MAX_SIZE).contains(&size) {
            return Err(TextError::InvalidSize);
        }
        skrifa::FontRef::from_index(&data, index).map_err(|_| TextError::InvalidFont)?;
        swash::FontRef::from_index(&data, index as usize).ok_or(TextError::InvalidFont)?;
        let shaper_font =
            harfrust::Font::new(data.clone(), index).ok_or(TextError::InvalidFont)?;
        let units_per_em = f32::from(shaper_font.units_per_em()).max(1.0);
        Ok(Self {
            data: Arc::new(data),
            index,
            shaper_font,
            units_per_em,
            size,
            scale: 1,
            glyphs: GlyphCache::new(),
        })
    }

    pub fn size(&self) -> f32 {
        self.size
    }

    /// Changes device scale and invalidates scale-dependent cached glyphs.
    pub fn set_scale(&mut self, scale: u32) {
        let scale = scale.max(1);
        if scale != self.scale {
            self.scale = scale;
            self.glyphs.clear();
        }
    }

    pub fn ascent(&self) -> f32 {
        metrics::ascent(&self.data, self.index, self.size)
    }

    pub fn line_height(&self) -> f32 {
        metrics::line_height(&self.data, self.index, self.size)
    }

    /// Width in logical pixels of one shaped line.
    pub fn measure(&self, text: &str) -> f32 {
        let units: i64 = shaping::shape(&self.shaper_font, text)
            .iter()
            .map(|glyph| i64::from(glyph.x_advance))
            .sum();
        units as f32 * self.size / self.units_per_em
    }

    /// Shortens text with an ellipsis until it fits the requested width.
    pub fn fit(&self, text: &str, max_width: f32) -> String {
        if self.measure(text) <= max_width {
            return text.to_owned();
        }
        let mut graphemes: Vec<&str> =
            UnicodeSegmentation::graphemes(text, true).collect();
        while graphemes.pop().is_some() {
            let candidate = graphemes.concat() + "…";
            if self.measure(&candidate) <= max_width {
                return candidate;
            }
        }
        String::new()
    }

    /// Shapes and paints one line, preserving color glyph images when present.
    pub fn draw(
        &mut self,
        canvas: &mut Canvas,
        x: f32,
        baseline_y: f32,
        text: &str,
        color: Color,
    ) {
        self.set_scale(canvas.scale());
        let factor = self.size * self.scale as f32 / self.units_per_em;
        let baseline = (baseline_y * self.scale as f32).round() as i32;
        let mut pen = x * self.scale as f32;
        for shaped in shaping::shape(&self.shaper_font, text) {
            let origin = pen + shaped.x_offset as f32 * factor;
            pen += shaped.x_advance as f32 * factor;
            let Some(glyph) = self.glyphs.get(
                &self.data,
                self.index,
                self.size,
                self.scale,
                shaped.glyph_id,
            ) else {
                continue;
            };
            raster::paint(canvas, glyph, origin.round() as i32, baseline, color);
        }
    }
}
