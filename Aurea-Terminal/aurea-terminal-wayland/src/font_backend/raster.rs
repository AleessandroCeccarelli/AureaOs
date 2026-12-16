// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Swash rasterization of one glyph into an Aurea glyph image.

use swash::scale::image::Content;
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::{Angle, Format, Transform};

use super::face::Face;
use crate::{GlyphBitmap, GlyphPixelFormat, MAX_GLYPH_BYTES};

/// Synthetic slant used when a family has no italic face (14 degrees).
const SYNTHETIC_ITALIC_DEGREES: f32 = 14.0;
/// Synthetic emboldening in pixels.
const SYNTHETIC_BOLD_STRENGTH: f32 = 0.6;

#[derive(Default)]
pub(super) struct Rasterizer {
    context: ScaleContext,
}

impl Rasterizer {
    /// Returns `None` for empty glyphs (spaces) and for images that exceed bounds.
    pub(super) fn rasterize(
        &mut self,
        face: &Face,
        glyph_id: u32,
        size_px: f32,
        synthetic_bold: bool,
        synthetic_italic: bool,
    ) -> Option<GlyphBitmap> {
        let font = face.swash()?;
        let glyph_id = u16::try_from(glyph_id).ok()?;
        let mut scaler = self.context.builder(font).size(size_px).hint(false).build();
        let mut render = Render::new(&[
            Source::ColorOutline(0),
            Source::ColorBitmap(StrikeWith::BestFit),
            Source::Outline,
        ]);
        render.format(Format::Alpha);
        if synthetic_bold {
            render.embolden(SYNTHETIC_BOLD_STRENGTH);
        }
        if synthetic_italic {
            render.transform(Some(Transform::skew(
                Angle::from_degrees(SYNTHETIC_ITALIC_DEGREES),
                Angle::from_degrees(0.0),
            )));
        }
        let image = render.render(&mut scaler, glyph_id)?;
        let width = u16::try_from(image.placement.width).ok()?;
        let height = u16::try_from(image.placement.height).ok()?;
        if width == 0 || height == 0 || image.data.len() > MAX_GLYPH_BYTES {
            return None;
        }
        let format = match image.content {
            Content::Mask => GlyphPixelFormat::Alpha8,
            Content::Color => GlyphPixelFormat::Rgba8,
            // Subpixel masks are never requested: the terminal blends alpha only.
            Content::SubpixelMask => return None,
        };
        Some(GlyphBitmap {
            width,
            height,
            bearing_x: i16::try_from(image.placement.left).ok()?,
            bearing_y: i16::try_from(image.placement.top).ok()?,
            format,
            pixels: image.data,
        })
    }
}
