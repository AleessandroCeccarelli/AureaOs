// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Raster
// Copyright (C) 2026 Alessandro Ceccarelli

//! A premultiplied RGBA canvas addressed in logical units.
//!
//! Callers draw in logical coordinates (the layout contracts of
//! `aurea-desktop-api`); the canvas multiplies by its integer `scale`. The
//! same drawing code therefore produces a 2x raster for a laptop and an 8x
//! raster for a 4K panel.

use std::sync::Arc;

use aurea_desktop_api::appearance::ColorScheme;
use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_human_interfaces::localization::Locale;

use crate::{
    RasterSurface,
    text::{TextPainter, TextRun},
};

pub struct Canvas {
    pixels: Vec<u8>,
    width: usize,
    height: usize,
    scale: usize,
    painter: Arc<dyn TextPainter>,
}

impl Canvas {
    /// A transparent canvas covering `logical_width` x `logical_height` units.
    pub fn new(
        logical_width: f32,
        logical_height: f32,
        scale: usize,
        painter: Arc<dyn TextPainter>,
    ) -> Result<Self, String> {
        if scale == 0 || !logical_width.is_finite() || !logical_height.is_finite() {
            return Err("panel canvas needs a positive scale and finite size".to_owned());
        }
        let width = (logical_width * scale as f32).round() as usize;
        let height = (logical_height * scale as f32).round() as usize;
        if width == 0 || height == 0 {
            return Err("panel canvas has a zero dimension".to_owned());
        }
        if width > crate::surface::MAX_SIDE || height > crate::surface::MAX_SIDE {
            return Err("panel canvas exceeds the maximum raster size".to_owned());
        }
        Ok(Self {
            pixels: vec![0; width * height * 4],
            width,
            height,
            scale,
            painter,
        })
    }

    pub fn scale(&self) -> usize {
        self.scale
    }

    pub fn width_px(&self) -> usize {
        self.width
    }

    pub fn height_px(&self) -> usize {
        self.height
    }

    /// Replaces the pixels under a rounded rectangle with `color`
    /// (straight-alpha RGBA, premultiplied on write). Edges are antialiased
    /// by blending with what was there, so a fill never punches a hole.
    pub fn fill_round(&mut self, rect: DockPresentationRect, radius: f32, color: [u8; 4]) {
        self.paint(rect, radius, color, false);
    }

    /// Composites `color` (straight alpha) over the existing pixels.
    pub fn blend_round(&mut self, rect: DockPresentationRect, radius: f32, color: [u8; 4]) {
        self.paint(rect, radius, color, true);
    }

    /// Replaces the pixels under a plain rectangle.
    pub fn fill_rect(&mut self, rect: DockPresentationRect, color: [u8; 4]) {
        self.paint(rect, 0.0, color, false);
    }

    /// Draws one line of text; `baseline` and `x` are logical units, `size` is
    /// the logical font size.
    pub fn text(
        &mut self,
        text: &str,
        x: f32,
        baseline: f32,
        size: f32,
        color: [u8; 3],
    ) -> Result<(), String> {
        let scale = self.scale as f32;
        let run = TextRun {
            text,
            origin_x: (x * scale).round() as i32,
            baseline_y: (baseline * scale).round() as i32,
            pixel_size: size * scale,
            color,
        };
        self.painter
            .draw(&mut self.pixels, (self.width, self.height), &run)
    }

    /// Draws `text` with its glyphs centered in `[left, left + width]`
    /// (logical units). The painter's real ink extent is used when it can
    /// measure; otherwise the width is estimated from the character count.
    pub fn text_centered(
        &mut self,
        text: &str,
        (left, width): (f32, f32),
        baseline: f32,
        size: f32,
        color: [u8; 3],
    ) -> Result<(), String> {
        let scale = self.scale as f32;
        let x = match self.painter.measure(text, size * scale) {
            Some(extent) => left + (width - extent.width / scale) / 2.0 - extent.left / scale,
            None => {
                let estimate = text.chars().count() as f32 * size * 0.55;
                left + (width - estimate).max(8.0) / 2.0
            }
        };
        self.text(text, x, baseline, size, color)
    }

    pub fn finish(self) -> Result<RasterSurface, String> {
        RasterSurface::new(self.width, self.height, self.pixels).map_err(|error| error.to_string())
    }

    fn paint(&mut self, rect: DockPresentationRect, radius: f32, color: [u8; 4], blend: bool) {
        let scale = self.scale as f32;
        let (left, top) = (rect.x * scale, rect.y * scale);
        let (right, bottom) = (
            (rect.x + rect.width) * scale,
            (rect.y + rect.height) * scale,
        );
        if !(right > left && bottom > top) {
            return;
        }
        let radius = (radius * scale)
            .min((right - left) / 2.0)
            .min((bottom - top) / 2.0)
            .max(0.0);
        let alpha = f32::from(color[3]) / 255.0;
        let source = [
            f32::from(color[0]) * alpha,
            f32::from(color[1]) * alpha,
            f32::from(color[2]) * alpha,
            f32::from(color[3]),
        ];
        let x_range =
            left.floor().max(0.0) as usize..(right.ceil().max(0.0) as usize).min(self.width);
        let y_range =
            top.floor().max(0.0) as usize..(bottom.ceil().max(0.0) as usize).min(self.height);
        for y in y_range {
            let py = y as f32 + 0.5;
            let edge_y = (py - top).min(bottom - py);
            for x in x_range.clone() {
                let px = x as f32 + 0.5;
                let edge_x = (px - left).min(right - px);
                let corner_x = (left + radius - px).max(px - (right - radius)).max(0.0);
                let corner_y = (top + radius - py).max(py - (bottom - radius)).max(0.0);
                let corner = (radius - corner_x.hypot(corner_y) + 0.5).clamp(0.0, 1.0);
                let coverage =
                    (edge_x + 0.5).clamp(0.0, 1.0) * (edge_y + 0.5).clamp(0.0, 1.0) * corner;
                if coverage <= 0.0 {
                    continue;
                }
                let offset = (y * self.width + x) * 4;
                let keep = if blend {
                    1.0 - alpha * coverage
                } else {
                    1.0 - coverage
                };
                for (target, value) in self.pixels[offset..offset + 4].iter_mut().zip(source) {
                    let below = f32::from(*target);
                    *target = (value * coverage + below * keep).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

/// What every builder needs besides its own state: who draws glyphs, how
/// dense the raster is, and the appearance and language to draw in.
#[derive(Clone)]
pub struct PanelStyle {
    pub painter: Arc<dyn TextPainter>,
    pub raster_scale: usize,
    pub scheme: ColorScheme,
    pub locale: Locale,
}

impl PanelStyle {
    pub fn canvas(&self, logical_width: f32, logical_height: f32) -> Result<Canvas, String> {
        Canvas::new(
            logical_width,
            logical_height,
            self.raster_scale,
            Arc::clone(&self.painter),
        )
    }
}
