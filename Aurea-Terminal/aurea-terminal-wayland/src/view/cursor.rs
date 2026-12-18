// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! The text cursor: bar, block or underline, blinking while focused.

use std::time::{Duration, Instant};

use aurea_terminal_runtime::TerminalCursorStyle;

use super::TerminalView;
use super::geometry::{CONTENT_PAD_X, CONTENT_PAD_Y};
use crate::Color;
use crate::chrome::Canvas;

/// Half period of the blink, the common desktop value.
const BLINK_HALF_PERIOD: Duration = Duration::from_millis(530);
/// Coverage of the translucent block so the glyph below stays readable.
const BLOCK_COVERAGE: u32 = 120;

/// Whether a blink started at `epoch` shows the cursor at `now`.
pub(super) fn blink_phase_on(epoch: Instant, now: Instant) -> bool {
    let elapsed = now.saturating_duration_since(epoch).as_millis();
    (elapsed / BLINK_HALF_PERIOD.as_millis()).is_multiple_of(2)
}

impl TerminalView {
    /// Cursor visibility right now: always on unless blinking while focused.
    pub(super) fn cursor_blink_on(&self) -> bool {
        !self.app.preferences().cursor_blink()
            || !self.focused
            || blink_phase_on(self.cursor_epoch, Instant::now())
    }

    /// Restart the blink so the cursor is solid while the user types or moves.
    pub(super) fn restart_cursor_blink(&mut self) {
        self.cursor_epoch = Instant::now();
        self.cursor_shown = true;
        self.dirty = true;
    }

    /// Request a frame when the blink flips.
    pub(super) fn tick_cursor_blink(&mut self) {
        let on = self.cursor_blink_on();
        if on != self.cursor_shown {
            self.cursor_shown = on;
            self.dirty = true;
        }
    }

    /// Draw the cursor at (`row`, `column`) of the visible grid.
    pub(super) fn paint_cursor(
        &self,
        bytes: &mut [u8],
        (column, row): (usize, usize),
        color: Color,
    ) {
        if !self.cursor_blink_on() {
            return;
        }
        let metrics = self.painter.metrics();
        let k = self.scale;
        let (cell_w, cell_h) = (
            u32::from(metrics.cell_width),
            u32::from(metrics.cell_height),
        );
        let x = CONTENT_PAD_X * k + column as u32 * cell_w;
        let y = (self.painter.strip_height() + CONTENT_PAD_Y) * k + row as u32 * cell_h;
        let mut canvas = Canvas::new(bytes, self.width * k, k);
        let thick = 2 * k;
        if !self.focused {
            // Unfocused windows show a hollow block whatever the style.
            canvas.fill_px(x, y, cell_w, k, color);
            canvas.fill_px(x, y + cell_h - k, cell_w, k, color);
            canvas.fill_px(x, y, k, cell_h, color);
            canvas.fill_px(x + cell_w - k, y, k, cell_h, color);
            return;
        }
        match self.app.preferences().cursor_style() {
            TerminalCursorStyle::Bar => canvas.fill_px(x, y, thick, cell_h, color),
            TerminalCursorStyle::Underline => {
                canvas.fill_px(x, y + cell_h.saturating_sub(thick), cell_w, thick, color);
            }
            TerminalCursorStyle::Block => {
                for row in y..y + cell_h {
                    for pixel in x..x + cell_w {
                        canvas.blend(pixel, row, color, BLOCK_COVERAGE);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/view_cursor_tests.rs"]
mod tests;
