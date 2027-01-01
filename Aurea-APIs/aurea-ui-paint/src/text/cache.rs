// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use std::collections::HashMap;

use swash::scale::ScaleContext;

use super::{glyph::Glyph, raster};

/// Maximum number of cached glyph results for one face and size.
const MAX_CACHED_GLYPHS: usize = 4096;

/// Owns scale-dependent glyph images and their rasterizer context.
pub(super) struct GlyphCache {
    entries: HashMap<u32, Option<Glyph>>,
    scaler: ScaleContext,
}

impl GlyphCache {
    pub(super) fn new() -> Self {
        Self {
            entries: HashMap::new(),
            scaler: ScaleContext::new(),
        }
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
    }

    pub(super) fn get(
        &mut self,
        data: &[u8],
        index: u32,
        size: f32,
        scale: u32,
        glyph_id: u32,
    ) -> Option<&Glyph> {
        if !self.entries.contains_key(&glyph_id) {
            if self.entries.len() >= MAX_CACHED_GLYPHS {
                self.entries.clear();
            }
            let image = raster::rasterize(
                data,
                index,
                size,
                scale,
                &mut self.scaler,
                glyph_id,
            );
            self.entries.insert(glyph_id, image);
        }
        self.entries.get(&glyph_id)?.as_ref()
    }
}
