// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! The compositor's glyph rasterizer exposed through the neutral
//! `aurea_panel_raster::TextPainter` seam.
//!
//! This is the only place where shell raster code reaches the compositor text
//! path. When the shared font service replaces it, this adapter is swapped for
//! one that calls the service; the shell raster crate does not change.

use std::sync::{Arc, OnceLock};

use aurea_panel_raster::{InkExtent, TextPainter, TextRun, ink_extent};

use super::text::draw_ui_text;

struct CompositorTextPainter;

impl TextPainter for CompositorTextPainter {
    fn draw(
        &self,
        pixels: &mut [u8],
        size: (usize, usize),
        run: &TextRun<'_>,
    ) -> Result<(), String> {
        draw_ui_text(
            pixels,
            size.0,
            size.1,
            run.text,
            run.origin_x,
            run.baseline_y,
            run.pixel_size,
            run.color,
        )
    }

    fn measure(&self, text: &str, pixel_size: f32) -> Option<InkExtent> {
        ink_extent(self, text, pixel_size)
    }
}

/// The process-wide painter handed to every shell raster builder.
pub(crate) fn shared_text_painter() -> Arc<dyn TextPainter> {
    static PAINTER: OnceLock<Arc<dyn TextPainter>> = OnceLock::new();
    Arc::clone(PAINTER.get_or_init(|| Arc::new(CompositorTextPainter)))
}
