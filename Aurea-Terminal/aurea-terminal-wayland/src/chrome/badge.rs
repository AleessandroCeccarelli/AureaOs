// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! A small pill of text over the terminal content, such as the read-only mark.

use super::canvas::Canvas;
use super::flatten;
use crate::TerminalPalette;
use crate::font_backend::UiFont;

const HEIGHT: u32 = 26;
const PADDING: f32 = 12.0;

/// Paint `text` in a pill whose top-right corner is at (`right`, `top`),
/// logical pixels, into `bytes` (ARGB8888, device `width`, `scale`).
pub fn paint_badge(
    bytes: &mut [u8],
    (width, scale): (u32, u32),
    palette: TerminalPalette,
    font: &mut UiFont,
    text: &str,
    (right, top): (u32, u32),
) {
    let text_width = font.measure(text);
    let pill = (text_width + 2.0 * PADDING).ceil() as u32;
    let left = right.saturating_sub(pill);
    let mut canvas = Canvas::new(bytes, width, scale);
    let border = flatten(palette.border, palette.tab_active);
    canvas.fill_rounded((left, top, pill, HEIGHT), HEIGHT / 2, border, 255);
    canvas.fill_rounded(
        (left + 1, top + 1, pill - 2, HEIGHT - 2),
        HEIGHT / 2 - 1,
        palette.tab_active,
        255,
    );
    let baseline = top as f32 + (HEIGHT as f32 - font.line_height()) / 2.0 + font.ascent();
    let color = palette.text_primary;
    font.draw(
        canvas.bytes,
        width,
        (left as f32 + PADDING, baseline.round() as i32),
        text,
        (color.red, color.green, color.blue),
    );
}
