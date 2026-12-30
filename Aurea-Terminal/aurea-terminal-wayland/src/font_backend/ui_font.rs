// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Proportional system font used for window chrome text (menus, tab titles).
//!
//! The terminal grid stays monospace; chrome text follows the shared AureaOS
//! font catalog and uses the catalog's primary proportional face.

use std::path::PathBuf;

use aurea_font_services::{CatalogGeneration, FontCatalog};

use skrifa::MetadataProvider;
use skrifa::instance::{LocationRef, Size};

use super::cache::{GlyphCache, GlyphKey};
use super::error::FontBackendError;
use super::face::Face;
use super::metrics::validate_size;
use super::raster::Rasterizer;
use super::shaping;
use crate::{GlyphPixelFormat, TextDirection};

pub struct UiFont {
    face: Face,
    rasterizer: Rasterizer,
    cache: GlyphCache,
    size_px: f32,
    /// Integer output scale: public metrics stay logical, glyphs are device size.
    output_scale: f32,
    ascent: f32,
    line_height: f32,
}

impl UiFont {
    pub fn new(size_px: f32) -> Result<Self, FontBackendError> {
        Self::with_scale(size_px, 1)
    }

    /// Build chrome typography from the same resolved family as the terminal grid.
    pub fn with_family(
        size_px: f32,
        scale: u32,
        family_name: Option<&str>,
    ) -> Result<Self, FontBackendError> {

    /// `size_px` is logical; glyphs are rasterized at `size_px * scale`.
    ///
    /// The catalog is loaded from the curated AureaOS font root. No ambient
    /// filesystem scan or renderer-local family ranking is performed here.
    pub fn with_scale(size_px: f32, scale: u32) -> Result<Self, FontBackendError> {
        let root = std::env::var_os("AUREA_FONT_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/share/fonts/aureaos"));
        let catalog = FontCatalog::load_curated(&root, CatalogGeneration(1))
            .map_err(|_| FontBackendError::NoUiFont)?;
        let handle = match family_name {
            Some(name) => catalog
                .faces()
                .filter(|face| face.family.eq_ignore_ascii_case(name))
                .filter(|face| face.style == aurea_font_services::FontFaceStyle::Normal)
                .min_by_key(|face| (face.weight.0.abs_diff(400), face.id))
                .and_then(|face| catalog.face(face.id)),
            None => catalog.primary_face(),
        }
        .ok_or(FontBackendError::NoUiFont)?;
        let face = Face::from_bytes(handle.font_data().to_vec(), handle.info().face_index)?;
        Self::from_face(face, size_px, scale)
    }

    /// Uses the catalog primary family when no resolved family is supplied.
    pub fn with_scale(size_px: f32, scale: u32) -> Result<Self, FontBackendError> {
        Self::with_family(size_px, scale, None)
    }

    fn from_face(face: Face, size_px: f32, scale: u32) -> Result<Self, FontBackendError> {
        let output_scale = scale.max(1) as f32;
        let size_px = validate_size(size_px * output_scale)?;
        let font = face.skrifa().ok_or(FontBackendError::InvalidFont)?;
        let metrics = font.metrics(Size::new(size_px), LocationRef::default());
        Ok(Self {
            ascent: metrics.ascent.max(0.0) / output_scale,
            line_height: (metrics.ascent - metrics.descent + metrics.leading.max(0.0))
                / output_scale,
            output_scale,
            face,
            rasterizer: Rasterizer::default(),
            cache: GlyphCache::default(),
            size_px,
        })
    }

    /// Distance from the top of a text line to the baseline.
    pub fn ascent(&self) -> f32 {
        self.ascent
    }

    pub fn line_height(&self) -> f32 {
        self.line_height
    }

    fn scale(&self) -> f32 {
        self.size_px / f32::from(shaping::units_per_em(&self.face)).max(1.0)
    }

    /// Width in logical pixels of `text` on one line.
    pub fn measure(&self, text: &str) -> f32 {
        shaping::shape(&self.face, text, TextDirection::LeftToRight).map_or(0.0, |glyphs| {
            glyphs
                .iter()
                .map(|glyph| glyph.x_advance as f32)
                .sum::<f32>()
                * self.scale()
                / self.output_scale
        })
    }

    /// `text`, shortened with an ellipsis until it fits `max_px`.
    pub fn fit(&self, text: &str, max_px: f32) -> String {
        if self.measure(text) <= max_px {
            return text.to_owned();
        }
        let mut chars: Vec<char> = text.chars().collect();
        while !chars.is_empty() {
            chars.pop();
            let candidate: String = chars.iter().collect::<String>() + "…";
            if self.measure(&candidate) <= max_px {
                return candidate;
            }
        }
        String::new()
    }

    /// Draw `text` with its baseline at `baseline_y` onto ARGB8888 `bytes`.
    pub fn draw(
        &mut self,
        bytes: &mut [u8],
        width: u32,
        (x, baseline_y): (f32, i32),
        text: &str,
        (red, green, blue): (u8, u8, u8),
    ) {
        let Some(glyphs) = shaping::shape(&self.face, text, TextDirection::LeftToRight) else {
            return;
        };
        let scale = self.scale();
        let k = self.output_scale;
        let baseline_y = (baseline_y as f32 * k).round() as i32;
        let mut pen = x * k;
        for glyph in glyphs {
            let key = GlyphKey {
                face: 0,
                glyph_id: glyph.glyph_id,
                synthetic_bold: false,
                synthetic_italic: false,
            };
            if self.cache.get(&key).is_none() {
                let image = self.rasterizer.rasterize(
                    &self.face,
                    glyph.glyph_id,
                    self.size_px,
                    false,
                    false,
                );
                self.cache.insert(key, image);
            }
            let origin = pen + glyph.x_offset as f32 * scale;
            pen += glyph.x_advance as f32 * scale;
            let Some(Some(bitmap)) = self.cache.get(&key) else {
                continue;
            };
            if bitmap.format != GlyphPixelFormat::Alpha8 {
                continue;
            }
            let left = origin.round() as i32 + i32::from(bitmap.bearing_x);
            let top = baseline_y - i32::from(bitmap.bearing_y);
            for row in 0..i32::from(bitmap.height) {
                for column in 0..i32::from(bitmap.width) {
                    let (px, py) = (left + column, top + row);
                    if px < 0 || py < 0 || px as u32 >= width {
                        continue;
                    }
                    let alpha =
                        u32::from(bitmap.pixels[(row * i32::from(bitmap.width) + column) as usize]);
                    let offset = ((py as u32 * width + px as u32) * 4) as usize;
                    let Some(dst) = bytes.get_mut(offset..offset + 4) else {
                        continue;
                    };
                    for (channel, value) in [(0, blue), (1, green), (2, red)] {
                        dst[channel] = ((u32::from(dst[channel]) * (255 - alpha)
                            + u32::from(value) * alpha)
                            / 255) as u8;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui_font_tests.rs"]
mod tests;
