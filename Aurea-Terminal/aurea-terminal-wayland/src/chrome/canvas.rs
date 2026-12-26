// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pixel primitives on an ARGB8888 buffer (little endian: B, G, R, A).

use crate::Color;

/// Drawing surface. Shapes are positioned in logical pixels; the canvas
/// multiplies by the integer output `scale`, so callers never see device pixels.
pub struct Canvas<'a> {
    pub bytes: &'a mut [u8],
    /// Surface width in device pixels.
    pub width: u32,
    pub scale: u32,
}

impl<'a> Canvas<'a> {
    pub fn new(bytes: &'a mut [u8], width: u32, scale: u32) -> Self {
        Self {
            bytes,
            width,
            scale: scale.max(1),
        }
    }
}

impl Canvas<'_> {
    /// Blend `color` over the opaque pixel with `coverage` 0..=255.
    pub fn blend(&mut self, x: u32, y: u32, color: Color, coverage: u32) {
        if x >= self.width || coverage == 0 {
            return;
        }
        let offset = ((y * self.width + x) * 4) as usize;
        if let Some(pixel) = self.bytes.get_mut(offset..offset + 4) {
            for (channel, value) in [(0, color.blue), (1, color.green), (2, color.red)] {
                pixel[channel] = ((u32::from(pixel[channel]) * (255 - coverage)
                    + u32::from(value) * coverage)
                    / 255) as u8;
            }
            pixel[3] = 255;
        }
    }

    /// Fill a rectangle given in logical pixels.
    pub fn fill(&mut self, x: u32, y: u32, w: u32, h: u32, color: Color) {
        let k = self.scale;
        self.fill_px(x * k, y * k, w * k, h * k, color);
    }

    /// Fill a rectangle given in device pixels.
    pub fn fill_px(&mut self, x: u32, y: u32, w: u32, h: u32, color: Color) {
        for row in y..y + h {
            for column in x..(x + w).min(self.width) {
                self.blend(column, row, color, 255);
            }
        }
    }

    /// Rectangle whose top corners are rounded with `radius` (logical pixels).
    pub fn fill_top_rounded(&mut self, rect: (u32, u32, u32, u32), radius: u32, color: Color) {
        let k = self.scale;
        let (x, y, w, h) = rect;
        self.top_rounded_px((x * k, y * k, w * k, h * k), radius * k, color);
    }

    fn top_rounded_px(&mut self, (x, y, w, h): (u32, u32, u32, u32), radius: u32, color: Color) {
        for row in 0..h {
            let mut inset = 0.0f32;
            if row < radius {
                let dy = radius as f32 - row as f32 - 0.5;
                inset = radius as f32 - ((radius * radius) as f32 - dy * dy).max(0.0).sqrt();
            }
            let whole = inset.floor() as u32;
            let edge = ((1.0 - inset.fract()) * 255.0) as u32;
            let (left, right) = (x + whole, x + w - whole);
            for column in left + 1..right.saturating_sub(1) {
                self.blend(column, y + row, color, 255);
            }
            if inset > 0.0 {
                self.blend(left, y + row, color, edge);
                self.blend(right.saturating_sub(1), y + row, color, edge);
            } else {
                self.blend(left, y + row, color, 255);
                self.blend(right.saturating_sub(1), y + row, color, 255);
            }
        }
    }

    /// Rectangle with all corners rounded, blended with `alpha` 0..=255 (logical pixels).
    pub fn fill_rounded(
        &mut self,
        rect: (u32, u32, u32, u32),
        radius: u32,
        color: Color,
        alpha: u32,
    ) {
        let k = self.scale;
        let (x, y, w, h) = rect;
        self.rounded_px((x * k, y * k, w * k, h * k), radius * k, color, alpha);
    }

    fn rounded_px(
        &mut self,
        (x, y, w, h): (u32, u32, u32, u32),
        radius: u32,
        color: Color,
        alpha: u32,
    ) {
        let r = radius.min(w / 2).min(h / 2) as f32;
        for row in 0..h {
            for column in 0..w {
                let (fx, fy) = (column as f32 + 0.5, row as f32 + 0.5);
                let cx = fx.clamp(r, w as f32 - r);
                let cy = fy.clamp(r, h as f32 - r);
                let distance = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
                let coverage = (r + 0.5 - distance).clamp(0.0, 1.0);
                self.blend(x + column, y + row, color, (coverage * alpha as f32) as u32);
            }
        }
    }

    /// Anti-aliased line segment with round ends; positions and `thickness` in
    /// logical pixels.
    pub fn line(&mut self, from: (f32, f32), to: (f32, f32), thickness: f32, color: Color) {
        let k = self.scale as f32;
        let (a, b, half) = (
            (from.0 * k, from.1 * k),
            (to.0 * k, to.1 * k),
            thickness * k / 2.0,
        );
        let x0 = (a.0.min(b.0) - half - 1.0).max(0.0) as u32;
        let y0 = (a.1.min(b.1) - half - 1.0).max(0.0) as u32;
        let x1 = (a.0.max(b.0) + half + 2.0) as u32;
        let y1 = (a.1.max(b.1) + half + 2.0) as u32;
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length_sq = (dx * dx + dy * dy).max(f32::EPSILON);
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                let t = ((px * dx + py * dy) / length_sq).clamp(0.0, 1.0);
                let distance = ((px - t * dx).powi(2) + (py - t * dy).powi(2)).sqrt();
                let coverage = (half + 0.5 - distance).clamp(0.0, 1.0);
                self.blend(x, y, color, (coverage * 255.0) as u32);
            }
        }
    }

    /// Anti-aliased disc (`thickness` 0.0) or ring (logical pixels).
    pub fn circle(&mut self, center: (f32, f32), radius: f32, thickness: f32, color: Color) {
        let k = self.scale as f32;
        self.circle_px(
            (center.0 * k, center.1 * k),
            radius * k,
            thickness * k,
            color,
        );
    }

    fn circle_px(&mut self, (cx, cy): (f32, f32), radius: f32, thickness: f32, color: Color) {
        let (x0, y0) = (
            (cx - radius - 1.0).max(0.0) as u32,
            (cy - radius - 1.0).max(0.0) as u32,
        );
        let span = (radius * 2.0) as u32 + 3;
        for y in y0..y0 + span {
            for x in x0..x0 + span {
                let distance =
                    ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let mut coverage = (radius + 0.5 - distance).clamp(0.0, 1.0);
                if thickness > 0.0 {
                    coverage =
                        coverage.min((distance - (radius - thickness) + 0.5).clamp(0.0, 1.0));
                }
                self.blend(x, y, color, (coverage * 255.0) as u32);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_canvas_tests.rs"]
mod tests;
