// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::{Color, Radii, Rect};

/// A drawing surface over premultiplied BGRA bytes. Shapes are placed in
/// logical pixels; the canvas multiplies by the device `scale`.
pub struct Canvas<'a> {
    pixels: &'a mut [u8],
    width: u32,
    height: u32,
    scale: u32,
    clip: Option<(u32, u32, u32, u32)>,
}

impl<'a> Canvas<'a> {
    /// `width` and `height` are device pixels; `None` when `pixels` is not
    /// exactly `width * height * 4` bytes or a side is zero.
    pub fn new(pixels: &'a mut [u8], width: u32, height: u32, scale: u32) -> Option<Self> {
        if width == 0 || height == 0 || pixels.len() != width as usize * height as usize * 4 {
            return None;
        }
        Some(Self {
            pixels,
            width,
            height,
            scale: scale.max(1),
            clip: None,
        })
    }

    pub fn scale(&self) -> u32 {
        self.scale
    }

    /// Device pixels.
    pub fn device_size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Logical pixels.
    pub fn size(&self) -> (f32, f32) {
        (
            self.width as f32 / self.scale as f32,
            self.height as f32 / self.scale as f32,
        )
    }

    /// Limits all drawing to `area` (or lifts the limit with `None`).
    pub fn set_clip(&mut self, area: Option<Rect>) {
        self.clip = area.map(|rect| {
            let k = self.scale as f32;
            let left = (rect.x * k).floor().clamp(0.0, self.width as f32) as u32;
            let top = (rect.y * k).floor().clamp(0.0, self.height as f32) as u32;
            let right = (rect.right() * k).ceil().clamp(0.0, self.width as f32) as u32;
            let bottom = (rect.bottom() * k).ceil().clamp(0.0, self.height as f32) as u32;
            (left, top, right.max(left), bottom.max(top))
        });
    }

    /// Replaces every pixel by `color` (premultiplied on the way in).
    pub fn clear(&mut self, color: Color) {
        let pixel = premultiplied(color, 255);
        for chunk in self.pixels.chunks_exact_mut(4) {
            chunk.copy_from_slice(&pixel);
        }
    }

    /// Blends `color` over one device pixel with `coverage` 0..=255.
    pub fn blend(&mut self, x: u32, y: u32, color: Color, coverage: u32) {
        if x >= self.width || y >= self.height || coverage == 0 {
            return;
        }
        if let Some((left, top, right, bottom)) = self.clip
            && (x < left || x >= right || y < top || y >= bottom)
        {
            return;
        }
        let alpha = u32::from(color.alpha) * coverage.min(255) / 255;
        if alpha == 0 {
            return;
        }
        let source = premultiplied(color, alpha);
        let at = ((y * self.width + x) * 4) as usize;
        let target = &mut self.pixels[at..at + 4];
        let inverse = 255 - alpha;
        for channel in 0..4 {
            target[channel] = (u32::from(source[channel])
                + u32::from(target[channel]) * inverse / 255)
                .min(255) as u8;
        }
    }

    pub fn fill_rect(&mut self, rect: Rect, color: Color) {
        self.fill_rounded_rect(rect, Radii::default(), color);
    }

    pub fn fill_rounded_rect(&mut self, rect: Rect, radii: Radii, color: Color) {
        self.paint_shape(rect, radii, None, color);
    }

    /// A line of `width` logical pixels just inside the edge of the shape.
    pub fn stroke_rounded_rect(&mut self, rect: Rect, radii: Radii, width: f32, color: Color) {
        self.paint_shape(rect, radii, Some(width), color);
    }

    /// A straight line of `width` logical pixels between two points, with
    /// round ends, anti-aliased.
    pub fn stroke_line(&mut self, from: (f32, f32), to: (f32, f32), width: f32, color: Color) {
        let k = self.scale as f32;
        let (x0, y0, x1, y1) = (from.0 * k, from.1 * k, to.0 * k, to.1 * k);
        let half = (width * k).max(0.0) / 2.0;
        let left = (x0.min(x1) - half - 1.0).floor().max(0.0) as u32;
        let top = (y0.min(y1) - half - 1.0).floor().max(0.0) as u32;
        let right = ((x0.max(x1) + half + 1.0).ceil().max(0.0) as u32).min(self.width);
        let bottom = ((y0.max(y1) + half + 1.0).ceil().max(0.0) as u32).min(self.height);
        let (dx, dy) = (x1 - x0, y1 - y0);
        let length_squared = dx * dx + dy * dy;
        for row in top..bottom {
            for column in left..right {
                let (px, py) = (column as f32 + 0.5 - x0, row as f32 + 0.5 - y0);
                let along = if length_squared > 0.0 {
                    ((px * dx + py * dy) / length_squared).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let distance = ((px - along * dx).powi(2) + (py - along * dy).powi(2)).sqrt();
                let coverage = ((half + 0.5 - distance).clamp(0.0, 1.0) * 255.0).round() as u32;
                self.blend(column, row, color, coverage);
            }
        }
    }

    /// Paints the coverage of a rounded rectangle (a ring when `stroke` is
    /// set), from its signed distance to the edge: half a pixel either side
    /// of the edge fades, so edges are anti-aliased at any scale.
    fn paint_shape(&mut self, rect: Rect, radii: Radii, stroke: Option<f32>, color: Color) {
        let k = self.scale as f32;
        let (x, y, w, h) = (rect.x * k, rect.y * k, rect.width * k, rect.height * k);
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let left = (x - 1.0).floor().max(0.0) as u32;
        let top = (y - 1.0).floor().max(0.0) as u32;
        let right = ((x + w + 1.0).ceil().max(0.0) as u32).min(self.width);
        let bottom = ((y + h + 1.0).ceil().max(0.0) as u32).min(self.height);
        let (center_x, center_y) = (x + w / 2.0, y + h / 2.0);
        let (half_w, half_h) = (w / 2.0, h / 2.0);
        let limit = half_w.min(half_h);
        let ring = stroke.map(|width| (width * k).max(0.0));
        for row in top..bottom {
            for column in left..right {
                let (px, py) = (column as f32 + 0.5 - center_x, row as f32 + 0.5 - center_y);
                let radius = match (px < 0.0, py < 0.0) {
                    (true, true) => radii.top_left,
                    (false, true) => radii.top_right,
                    (false, false) => radii.bottom_right,
                    (true, false) => radii.bottom_left,
                } * k;
                let radius = radius.clamp(0.0, limit);
                let (qx, qy) = (px.abs() - (half_w - radius), py.abs() - (half_h - radius));
                let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
                let distance = outside + qx.max(qy).min(0.0) - radius;
                let coverage = match ring {
                    None => 0.5 - distance,
                    // Inside the edge and no deeper than the line width.
                    Some(width) => (0.5 - distance).min(distance + width + 0.5),
                };
                let coverage = (coverage.clamp(0.0, 1.0) * 255.0).round() as u32;
                self.blend(column, row, color, coverage);
            }
        }
    }
}

/// `color` scaled by `alpha`, as bytes in the order B, G, R, A.
fn premultiplied(color: Color, alpha: u32) -> [u8; 4] {
    let scale = |value: u8| (u32::from(value) * alpha / 255) as u8;
    [
        scale(color.blue),
        scale(color.green),
        scale(color.red),
        alpha as u8,
    ]
}
