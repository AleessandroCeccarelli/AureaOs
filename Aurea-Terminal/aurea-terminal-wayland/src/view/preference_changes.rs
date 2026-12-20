// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tells the host when the user's preferences changed, so it can save them.
//! The view does no file access of its own.

use aurea_terminal_runtime::TerminalPreferences;

use super::TerminalView;

impl TerminalView {
    /// The preferences to save, once, after they changed since the last call
    /// (or since start-up).
    pub fn take_preference_change(&mut self) -> Option<TerminalPreferences> {
        let current = self.app.preferences();
        if *current == self.persisted_preferences {
            return None;
        }
        self.persisted_preferences = current.clone();
        Some(self.persisted_preferences.clone())
    }
}
