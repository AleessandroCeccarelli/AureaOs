// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Small RGBA canvas and text helpers shared by shell-panel rasters
//! (clipboard flyout, notification toasts, system OSD).

use super::*;
use aurea_desktop_api::desktop::DockPresentationRect;

/// Raster density relative to logical pixels.
pub(super) const RASTER_SCALE: usize = 2;

pub(super) struct Canvas {
    pub(super) pixels: Vec<u8>,
    pub(super) width: usize,
    pub(super) height: usize,
}

impl Canvas {
    /// Replaces the pixels inside the rounded rectangle with `color`.
    ///
    /// `color` is a straight-alpha RGBA value; it is premultiplied on the way
    /// in because every compositor snapshot is premultiplied (the text raster
    /// below blends that way too). Writing a straight translucent color would
    /// make it far brighter than intended once the GPU blends it.
    pub(super) fn fill_round(&mut self, rect: DockPresentationRect, radius: f32, color: [u8; 4]) {
        self.paint_round(rect, radius, color, false);
    }

    /// Composites `color` (straight alpha) over what is already on the canvas.
    /// Used for overlays such as a level-bar fill on a translucent plate.
    pub(super) fn blend_round(&mut self, rect: DockPresentationRect, radius: f32, color: [u8; 4]) {
        self.paint_round(rect, radius, color, true);
    }

    fn paint_round(&mut self, rect: DockPresentationRect, radius: f32, color: [u8; 4], blend: bool) {
        let s = RASTER_SCALE as f32;
        let (l, t) = ((rect.x * s) as i32, (rect.y * s) as i32);
        let (r, b) = (
            ((rect.x + rect.width) * s) as i32,
            ((rect.y + rect.height) * s) as i32,
        );
        let radius = (radius * s)
            .min(((r - l) / 2) as f32)
            .min(((b - t) / 2) as f32);
        let alpha = u16::from(color[3]);
        let source = [
            (u16::from(color[0]) * alpha / 255) as u8,
            (u16::from(color[1]) * alpha / 255) as u8,
            (u16::from(color[2]) * alpha / 255) as u8,
            color[3],
        ];
        for y in t.max(0)..b.min(self.height as i32) {
            for x in l.max(0)..r.min(self.width as i32) {
                let dx = (l as f32 + radius - x as f32 - 0.5)
                    .max(x as f32 + 0.5 - (r as f32 - radius))
                    .max(0.0);
                let dy = (t as f32 + radius - y as f32 - 0.5)
                    .max(y as f32 + 0.5 - (b as f32 - radius))
                    .max(0.0);
                if dx * dx + dy * dy <= radius * radius {
                    let o = (y as usize * self.width + x as usize) * 4;
                    if blend {
                        let inverse = 255 - alpha;
                        for channel in 0..4 {
                            let below = u16::from(self.pixels[o + channel]);
                            self.pixels[o + channel] =
                                (u16::from(source[channel]) + below * inverse / 255).min(255) as u8;
                        }
                    } else {
                        self.pixels[o..o + 4].copy_from_slice(&source);
                    }
                }
            }
        }
    }

    pub(super) fn text(
        &mut self,
        text: &str,
        x: f32,
        baseline: f32,
        size: f32,
        color: [u8; 3],
    ) -> Result<(), String> {
        let s = RASTER_SCALE as f32;
        draw_ui_text(
            &mut self.pixels,
            self.width,
            self.height,
            text,
            (x * s) as i32,
            (baseline * s) as i32,
            size * s,
            color,
        )
    }
}

/// Greedy word wrap on character counts, at most `lines` lines.
pub(super) fn wrap(text: &str, max: usize, lines: usize) -> Vec<String> {
    // Wide (CJK) glyphs take about twice the width of Latin ones.
    let max = if text.chars().any(|c| c >= '\u{2E80}') {
        max / 2
    } else {
        max
    };
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let words = text.split_whitespace().flat_map(|word| {
        word.chars()
            .collect::<Vec<_>>()
            .chunks(max.max(1))
            .map(|chunk| chunk.iter().collect::<String>())
            .collect::<Vec<_>>()
    });
    for word in words {
        let word = word.as_str();
        let joined = current.chars().count() + 1 + word.chars().count();
        if !current.is_empty() && joined > max {
            out.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        out.push(current);
    }
    if out.len() > lines {
        out.truncate(lines);
        if let Some(last) = out.last_mut() {
            // The text continues beyond the last visible line: always say so.
            let mut shortened: String = last.chars().take(max.saturating_sub(1)).collect();
            while shortened.ends_with(char::is_whitespace) {
                shortened.pop();
            }
            shortened.push('…');
            *last = shortened;
        }
    }
    out
}

pub(super) fn truncate(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push('…');
    }
    out
}
