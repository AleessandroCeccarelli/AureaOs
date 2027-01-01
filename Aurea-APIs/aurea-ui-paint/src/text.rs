// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{collections::HashMap, sync::Arc};

use harfrust::{Buffer, ShapeOptions, ShaperFont};
use skrifa::{
    MetadataProvider,
    instance::{LocationRef, Size},
};
use swash::scale::{Render, ScaleContext, Source, StrikeWith, image::Content};
use swash::zeno::Format;

use crate::{Canvas, Color, TextError};

/// Most glyph pictures kept; the cache starts over when it is full.
const MAX_CACHED_GLYPHS: usize = 4096;
const MIN_SIZE: f32 = 1.0;
const MAX_SIZE: f32 = 512.0;

/// A glyph picture: a coverage mask, or finished colours (emoji).
struct Glyph {
    width: u32,
    height: u32,
    left: i32,
    top: i32,
    /// Alpha only, or R, G, B, A per pixel when `colored`.
    pixels: Vec<u8>,
    colored: bool,
}

/// One font face at one size, for interface text: measures, shortens and
/// draws a line of text. Metrics are logical pixels; glyphs are drawn at the
/// canvas scale.
pub struct TextFace {
    data: Arc<Vec<u8>>,
    index: u32,
    shaper_font: harfrust::Font,
    units_per_em: f32,
    /// Logical size in pixels.
    size: f32,
    scale: u32,
    scaler: ScaleContext,
    cache: HashMap<u32, Option<Glyph>>,
}

struct Shaped {
    glyph_id: u32,
    x_advance: i32,
    x_offset: i32,
}

impl TextFace {
    /// Loads the face `index` of the font file in `data`, at `size` logical pixels.
    pub fn from_bytes(data: Vec<u8>, index: u32, size: f32) -> Result<Self, TextError> {
        if !size.is_finite() || !(MIN_SIZE..=MAX_SIZE).contains(&size) {
            return Err(TextError::InvalidSize);
        }
        skrifa::FontRef::from_index(&data, index).map_err(|_| TextError::InvalidFont)?;
        swash::FontRef::from_index(&data, index as usize).ok_or(TextError::InvalidFont)?;
        let shaper_font = harfrust::Font::new(data.clone(), index).ok_or(TextError::InvalidFont)?;
        let units_per_em = f32::from(shaper_font.units_per_em()).max(1.0);
        Ok(Self {
            data: Arc::new(data),
            index,
            shaper_font,
            units_per_em,
            size,
            scale: 1,
            scaler: ScaleContext::new(),
            cache: HashMap::new(),
        })
    }

    pub fn size(&self) -> f32 {
        self.size
    }

    /// Draws at `scale` device pixels per logical pixel from now on.
    pub fn set_scale(&mut self, scale: u32) {
        let scale = scale.max(1);
        if scale != self.scale {
            self.scale = scale;
            self.cache.clear();
        }
    }

    fn metrics(&self) -> skrifa::metrics::Metrics {
        match skrifa::FontRef::from_index(&self.data, self.index) {
            Ok(font) => font.metrics(Size::new(self.size), LocationRef::default()),
            Err(_) => skrifa::metrics::Metrics::default(),
        }
    }

    /// Distance from the top of a line to its baseline.
    pub fn ascent(&self) -> f32 {
        self.metrics().ascent.max(0.0)
    }

    pub fn line_height(&self) -> f32 {
        let metrics = self.metrics();
        metrics.ascent - metrics.descent + metrics.leading.max(0.0)
    }

    fn shape(&self, text: &str) -> Vec<Shaped> {
        if text.is_empty() {
            return Vec::new();
        }
        let shaper_font = ShaperFont::new(&self.shaper_font);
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

    /// Width in logical pixels of `text` on one line.
    pub fn measure(&self, text: &str) -> f32 {
        let units: i64 = self
            .shape(text)
            .iter()
            .map(|glyph| i64::from(glyph.x_advance))
            .sum();
        units as f32 * self.size / self.units_per_em
    }

    /// `text`, shortened with an ellipsis until it fits `max_width`.
    pub fn fit(&self, text: &str, max_width: f32) -> String {
        if self.measure(text) <= max_width {
            return text.to_owned();
        }
        let mut chars: Vec<char> = text.chars().collect();
        while chars.pop().is_some() {
            let candidate = chars.iter().collect::<String>() + "…";
            if self.measure(&candidate) <= max_width {
                return candidate;
            }
        }
        String::new()
    }

    /// Draws `text` with its baseline at `baseline_y`, starting at `x`.
    pub fn draw(&mut self, canvas: &mut Canvas, x: f32, baseline_y: f32, text: &str, color: Color) {
        self.set_scale(canvas.scale());
        let k = self.scale as f32;
        let factor = self.size * k / self.units_per_em;
        let baseline = (baseline_y * k).round() as i32;
        let mut pen = x * k;
        for shaped in self.shape(text) {
            let origin = pen + shaped.x_offset as f32 * factor;
            pen += shaped.x_advance as f32 * factor;
            let Some(glyph) = self.glyph(shaped.glyph_id) else {
                continue;
            };
            let left = origin.round() as i32 + glyph.left;
            let top = baseline - glyph.top;
            for row in 0..glyph.height as i32 {
                for column in 0..glyph.width as i32 {
                    let (px, py) = (left + column, top + row);
                    if px < 0 || py < 0 {
                        continue;
                    }
                    let at = (row as usize * glyph.width as usize + column as usize)
                        * if glyph.colored { 4 } else { 1 };
                    if glyph.colored {
                        let p = &glyph.pixels[at..at + 4];
                        let tint = Color::rgba(p[0], p[1], p[2], p[3]);
                        canvas.blend(px as u32, py as u32, tint, 255);
                    } else {
                        canvas.blend(px as u32, py as u32, color, u32::from(glyph.pixels[at]));
                    }
                }
            }
        }
    }

    fn glyph(&mut self, glyph_id: u32) -> Option<&Glyph> {
        if !self.cache.contains_key(&glyph_id) {
            if self.cache.len() >= MAX_CACHED_GLYPHS {
                self.cache.clear();
            }
            let image = self.rasterize(glyph_id);
            self.cache.insert(glyph_id, image);
        }
        self.cache.get(&glyph_id)?.as_ref()
    }

    fn rasterize(&mut self, glyph_id: u32) -> Option<Glyph> {
        let font = swash::FontRef::from_index(&self.data, self.index as usize)?;
        let glyph_id = u16::try_from(glyph_id).ok()?;
        let size = self.size * self.scale as f32;
        let mut scaler = self.scaler.builder(font).size(size).hint(false).build();
        let mut render = Render::new(&[
            Source::ColorOutline(0),
            Source::ColorBitmap(StrikeWith::BestFit),
            Source::Outline,
        ]);
        render.format(Format::Alpha);
        let image = render.render(&mut scaler, glyph_id)?;
        let (width, height) = (image.placement.width, image.placement.height);
        if width == 0 || height == 0 || width > 4096 || height > 4096 {
            return None;
        }
        let colored = match image.content {
            Content::Mask => false,
            Content::Color => true,
            Content::SubpixelMask => return None,
        };
        Some(Glyph {
            width,
            height,
            left: image.placement.left,
            top: image.placement.top,
            pixels: image.data,
            colored,
        })
    }
}
