// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Launcher query storage and provider-facing normalization.

/// User-entered launcher search text.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LauncherQuery {
    text: String,
}

impl LauncherQuery {
    pub fn as_str(&self) -> &str { &self.text }

    /// Returns a stable query for case-insensitive provider matching.
    ///
    /// Consecutive whitespace is collapsed and leading/trailing whitespace is
    /// removed. The original text remains available for presentation.
    pub fn normalized(&self) -> String {
        self.text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
    }

    pub(super) fn set(&mut self, query: impl Into<String>) { self.text = query.into(); }

    pub(super) fn clear(&mut self) { self.text.clear(); }
}
