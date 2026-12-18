// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Jump between shell prompts (OSC 133;A marks) in the scrollback.

use aurea_terminal_core::{KeyCode, KeyModifiers};

use super::TerminalView;

/// Ctrl+Shift+Up / Ctrl+Shift+Down: previous or next prompt.
pub(super) fn prompt_jump_chord(code: &KeyCode, modifiers: KeyModifiers) -> Option<bool> {
    if !(modifiers.control && modifiers.shift && !modifiers.alt) {
        return None;
    }
    match code {
        KeyCode::Up => Some(false),
        KeyCode::Down => Some(true),
        _ => None,
    }
}

/// The prompt row to land on, given the row at the top of the view.
pub(super) fn target_prompt(prompts: &[usize], top_row: usize, forward: bool) -> Option<usize> {
    if forward {
        prompts.iter().copied().find(|&row| row > top_row)
    } else {
        prompts.iter().copied().rev().find(|&row| row < top_row)
    }
}

impl TerminalView {
    /// Scroll to the previous (`forward == false`) or next prompt.
    pub(super) fn jump_prompt(&mut self, forward: bool) {
        let Some(snapshot) = self.app.active_render_snapshot() else {
            return;
        };
        let total = snapshot.total_rows();
        let top = self.first_visible_row();
        match target_prompt(&snapshot.prompt_rows(), top, forward) {
            Some(row) => {
                self.app
                    .set_active_viewport_to_row(row, total, usize::from(self.rows));
            }
            None if forward => self.snap_to_bottom(),
            None => {}
        }
        self.dirty = true;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/view_prompt_jump_tests.rs"]
mod tests;
