// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal overlays
// Copyright (C) 2026 Alessandro Ceccarelli

//! Rename-tab prompt state: the text being typed.

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RenameState {
    text: String,
}

/// Longest tab name accepted, in characters.
pub const MAX_TAB_NAME_CHARS: usize = 64;

impl RenameState {
    /// Start from the tab's current custom name, if it has one.
    pub fn with(text: String) -> Self {
        Self { text }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn push_text(&mut self, text: &str) {
        for character in text.chars().filter(|c| !c.is_control()) {
            if self.text.chars().count() < MAX_TAB_NAME_CHARS {
                self.text.push(character);
            }
        }
    }

    pub fn backspace(&mut self) {
        self.text.pop();
    }

    /// The name to apply: trimmed, `None` to go back to the automatic title.
    pub fn accepted(&self) -> Option<String> {
        let trimmed = self.text.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/overlay_rename_tests.rs"]
mod tests;
