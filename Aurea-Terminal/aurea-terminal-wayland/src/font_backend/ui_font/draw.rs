// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_ui_paint::{Canvas, Color, TextRunManager};

/// Paints proportional chrome text into the terminal's premultiplied BGRA frame.
pub(super) fn draw(
    manager: &mut TextRunManager,
    bytes: &mut [u8],
    width: u32,
    scale: u32,
    x: f32,
    baseline_y: i32,
    text: &str,
    (red, green, blue): (u8, u8, u8),
) {
    let Some(row_bytes) = (width as usize).checked_mul(4) else {
        return;
    };
    if row_bytes == 0 || bytes.len() % row_bytes != 0 {
        return;
    }
    let Ok(height) = u32::try_from(bytes.len() / row_bytes) else {
        return;
    };
    let Some(mut canvas) = Canvas::new(bytes, width, height, scale) else {
        return;
    };
    let _ = manager.draw(
        &mut canvas,
        x,
        baseline_y as f32,
        text,
        Color::rgb(red, green, blue),
    );
}
