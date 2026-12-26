// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Thin overlay scrollbar at the right edge of the terminal grid.

use crate::Color;
use crate::chrome::Canvas;

const THUMB_WIDTH: u32 = 5;
/// Clear of the window's resize border on the right edge.
const EDGE_GAP: u32 = 10;
const MIN_THUMB: u32 = 28;

/// Thumb rectangle `(y, height)` inside the track `(top, bottom)`, or `None`
/// when everything is visible.
pub fn thumb_rect(
    (top, bottom): (u32, u32),
    (first_row, visible_rows, total_rows): (usize, usize, usize),
) -> Option<(u32, u32)> {
    if total_rows <= visible_rows || bottom <= top || total_rows == 0 {
        return None;
    }
    let track = (bottom - top) as f32;
    let thumb = (track * visible_rows as f32 / total_rows as f32)
        .max(MIN_THUMB as f32)
        .min(track);
    let travel = track - thumb;
    let max_first = (total_rows - visible_rows) as f32;
    let offset = travel * (first_row as f32 / max_first).clamp(0.0, 1.0);
    Some((top + offset as u32, thumb as u32))
}

/// Draw the thumb over a finished frame (`track` in logical pixels).
pub fn paint_scrollbar(
    bytes: &mut [u8],
    width: u32,
    scale: u32,
    track: (u32, u32),
    rows: (usize, usize, usize),
    color: Color,
) {
    let Some((y, height)) = thumb_rect(track, rows) else {
        return;
    };
    let mut canvas = Canvas::new(bytes, width, scale);
    let x = (width / scale.max(1)).saturating_sub(THUMB_WIDTH + EDGE_GAP);
    canvas.fill_rounded((x, y, THUMB_WIDTH, height), THUMB_WIDTH / 2, color, 110);
}

#[cfg(test)]
#[path = "../../tests/unit/view_scrollbar_tests.rs"]
mod tests;
