// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Launcher query storage, editing and provider-facing normalization.

/// Maximum number of Unicode scalar values accepted in a Launcher query.
pub const MAX_LAUNCHER_QUERY_CHARACTERS: usize = 128;

/// User-entered launcher search text.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LauncherQuery {
    text: String,
}

impl LauncherQuery {
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Returns a stable query for case-insensitive provider matching.
    ///
    /// Consecutive whitespace is collapsed and leading/trailing whitespace is
    /// removed. The original text remains available for presentation.
    pub fn normalized(&self) -> String {
        self.text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    pub(super) fn set(&mut self, query: impl Into<String>) {
        self.text = query
            .into()
            .chars()
            .filter(|character| !character.is_control())
            .take(MAX_LAUNCHER_QUERY_CHARACTERS)
            .collect();
    }

    pub(super) fn insert(&mut self, text: &str) {
        let remaining = MAX_LAUNCHER_QUERY_CHARACTERS.saturating_sub(self.text.chars().count());
        self.text.extend(
            text.chars()
                .filter(|character| !character.is_control())
                .take(remaining),
        );
    }

    pub(super) fn backspace(&mut self) {
        self.text.pop();
    }

    pub(super) fn delete_previous_word(&mut self) {
        let trimmed = self.text.trim_end();
        let boundary = trimmed
            .rfind(char::is_whitespace)
            .map(|index| trimmed[..index].trim_end().len())
            .unwrap_or(0);
        self.text.truncate(boundary);
    }

    pub(super) fn clear(&mut self) {
        self.text.clear();
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/launcher_query_tests.rs"]
mod tests;
