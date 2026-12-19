// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Windows-style Ctrl+C: copy while text is selected, interrupt otherwise.

use aurea_terminal_core::{KeyCode, KeyModifiers};

use super::TerminalView;

/// Exactly Ctrl+C, with no other modifier.
fn is_plain_ctrl_c(code: &KeyCode, modifiers: KeyModifiers) -> bool {
    matches!(code, KeyCode::Character(text) if text.eq_ignore_ascii_case("c"))
        && modifiers.control
        && !modifiers.shift
        && !modifiers.alt
        && !modifiers.super_key
}

impl TerminalView {
    /// Copies the selection and clears it, returning `true`, when `code` is
    /// plain Ctrl+C over a non-empty selection. Without a selection the key
    /// is left for the shell as the usual interrupt.
    pub(super) fn copy_with_chord(&mut self, code: &KeyCode, modifiers: KeyModifiers) -> bool {
        if !is_plain_ctrl_c(code, modifiers) || !self.has_selection() {
            return false;
        }
        self.copy_selection();
        self.app.set_selection(None);
        self.dirty = true;
        true
    }
}
