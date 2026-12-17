// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typing feedback for password prompts: the shell echoes nothing, so Terminal
//! draws one dot per typed character at the cursor. Nothing about the secret is
//! stored besides how many characters were typed.

use aurea_terminal_core::KeyCode;

use super::TerminalView;
use super::geometry::{CONTENT_PAD_X, CONTENT_PAD_Y};
use crate::Color;
use crate::chrome::Canvas;
use crate::input::KeyInput;

/// New dot count after `input` while a password prompt is active.
pub(super) fn next_dot_count(dots: usize, input: &KeyInput) -> usize {
    match input {
        KeyInput::Text(text) => dots + text.chars().count(),
        KeyInput::Key {
            code: KeyCode::Backspace,
            ..
        } => dots.saturating_sub(1),
        KeyInput::Key {
            code: KeyCode::Enter,
            ..
        } => 0,
        KeyInput::Key {
            code: KeyCode::Character(text),
            modifiers,
        } if modifiers.control && matches!(text.as_str(), "u" | "U" | "c" | "C" | "w" | "W") => 0,
        _ => dots,
    }
}

impl TerminalView {
    pub(super) fn password_prompt_active(&self) -> bool {
        self.app
            .active_runtime()
            .is_some_and(|runtime| runtime.password_prompt_active())
    }

    pub(super) fn track_password(&mut self, input: &KeyInput) {
        self.password_dots = if self.password_prompt_active() {
            next_dot_count(self.password_dots, input)
        } else {
            0
        };
        self.dirty = true;
    }

    /// Dots to draw after the cursor cell `(column, row)` of the visible grid.
    pub(super) fn paint_password_dots(
        &self,
        bytes: &mut [u8],
        cursor: (usize, usize),
        color: Color,
    ) {
        if self.password_dots == 0 || !self.password_prompt_active() {
            return;
        }
        let metrics = self.painter.metrics();
        let (cell_w, cell_h) = (
            f32::from(metrics.cell_width) / self.scale as f32,
            f32::from(metrics.cell_height) / self.scale as f32,
        );
        let mut canvas = Canvas::new(bytes, self.width * self.scale, self.scale);
        let top = (self.painter.strip_height() + CONTENT_PAD_Y) as f32;
        let y = top + (cursor.1 as f32 + 0.5) * cell_h;
        let columns = usize::from(self.columns);
        for index in 0..self.password_dots {
            let column = cursor.0 + index;
            if column >= columns {
                break;
            }
            let x = CONTENT_PAD_X as f32 + (column as f32 + 0.5) * cell_w;
            canvas.circle((x, y), cell_w * 0.28, 0.0, color);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/view_password_tests.rs"]
mod tests;
