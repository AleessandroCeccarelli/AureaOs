// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Raster
// Copyright (C) 2026 Alessandro Ceccarelli

//! The text seam and the plain-text helpers shared by the builders.

/// One line of text to rasterize, in device pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextRun<'a> {
    pub text: &'a str,
    /// Left edge of the run for left-to-right text.
    pub origin_x: i32,
    pub baseline_y: i32,
    pub pixel_size: f32,
    pub color: [u8; 3],
}

/// Draws shaped, premultiplied text into an RGBA8 buffer.
///
/// Implemented by whoever owns glyph rasterization (today the compositor's
/// text path; later the shared font service). `size` is `(width, height)` of
/// `pixels` in pixels.
pub trait TextPainter: Send + Sync {
    fn draw(
        &self,
        pixels: &mut [u8],
        size: (usize, usize),
        run: &TextRun<'_>,
    ) -> Result<(), String>;

    /// The horizontal ink extent `text` would cover at `pixel_size`, or
    /// `None` when the painter cannot tell. Painters that can rasterize
    /// implement this with [`ink_extent`]; builders then center on the real
    /// glyphs instead of an estimate.
    fn measure(&self, _text: &str, _pixel_size: f32) -> Option<InkExtent> {
        None
    }
}

/// Where the glyphs of a run actually are, relative to its origin, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InkExtent {
    /// Distance from the origin to the leftmost inked pixel (may be negative).
    pub left: f32,
    /// Width of the inked area.
    pub width: f32,
}

/// Measures `text` by rasterizing it once into a scratch buffer with `painter`.
pub fn ink_extent(painter: &dyn TextPainter, text: &str, pixel_size: f32) -> Option<InkExtent> {
    if text.is_empty() || !pixel_size.is_finite() || pixel_size < 1.0 {
        return None;
    }
    let margin = pixel_size.ceil() as usize;
    // Generous bound: wide and emoji glyphs take up to about 1.5 em.
    let width = ((text.chars().count() as f32 * pixel_size * 1.5).ceil() as usize + 2 * margin)
        .min(MAX_MEASURE_WIDTH);
    let height = (pixel_size * 2.0).ceil() as usize + 2;
    let mut pixels = vec![0_u8; width * height * 4];
    let run = TextRun {
        text,
        origin_x: margin as i32,
        baseline_y: (pixel_size * 1.4).round() as i32,
        pixel_size,
        color: [255, 255, 255],
    };
    painter.draw(&mut pixels, (width, height), &run).ok()?;
    let mut first = usize::MAX;
    let mut last = 0_usize;
    for row in pixels.chunks_exact(width * 4) {
        for (x, pixel) in row.chunks_exact(4).enumerate() {
            if pixel[3] != 0 {
                first = first.min(x);
                last = last.max(x);
            }
        }
    }
    (first != usize::MAX).then(|| InkExtent {
        left: first as f32 - margin as f32,
        width: (last - first + 1) as f32,
    })
}

const MAX_MEASURE_WIDTH: usize = 4096;

/// Greedy word wrap on character counts, at most `lines` lines. When text
/// remains beyond the last line, that line ends with an ellipsis.
pub fn wrap(text: &str, max: usize, lines: usize) -> Vec<String> {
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

/// At most `max` characters, with an ellipsis when something was cut.
pub fn truncate(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push('…');
    }
    out
}
