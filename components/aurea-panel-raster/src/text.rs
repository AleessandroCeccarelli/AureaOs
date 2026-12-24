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
}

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
