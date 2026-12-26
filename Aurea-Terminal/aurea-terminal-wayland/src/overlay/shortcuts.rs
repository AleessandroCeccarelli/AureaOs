// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal overlays
// Copyright (C) 2026 Alessandro Ceccarelli

//! The keyboard shortcut reference: every command with its current chord,
//! plus the chords that belong to overlays and the window rather than to a command.

use crate::dropdown::chord_text;
use crate::overlay::catalog::command_label;
use aurea_terminal_runtime::{TERMINAL_COMMANDS, TerminalShortcutMap};

/// Rows visible at once in the reference card.
pub const SHORTCUT_ROWS_SHOWN: usize = 12;

/// One line of the reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutRow {
    pub label: &'static str,
    pub chord: String,
}

/// Rows for every catalog command that has at least one chord, then the fixed
/// chords handled outside the shortcut map.
pub fn shortcut_rows(map: &TerminalShortcutMap) -> Vec<ShortcutRow> {
    use crate::labels::text;
    use aurea_human_interfaces::localization::TerminalText as T;
    let mut rows = Vec::new();
    for descriptor in TERMINAL_COMMANDS {
        let chords: Vec<String> = map
            .bindings()
            .iter()
            .filter(|binding| binding.command == descriptor.command)
            .map(|binding| chord_text(&binding.chord))
            .collect();
        if !chords.is_empty() {
            rows.push(ShortcutRow {
                label: command_label(descriptor.command),
                chord: chords.join("  /  "),
            });
        }
    }
    for (label, chord) in [
        (text(T::CommandPalette), "Ctrl+Shift+P"),
        (text(T::Preferences), "Ctrl+,"),
        (text(T::PreviousPrompt), "Ctrl+Shift+Up"),
        (text(T::NextPrompt), "Ctrl+Shift+Down"),
    ] {
        rows.push(ShortcutRow {
            label,
            chord: chord.to_owned(),
        });
    }
    rows
}

/// The reference card: the rows as they were when it opened, and the scroll position.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShortcutsState {
    rows: Vec<ShortcutRow>,
    first: usize,
}

impl ShortcutsState {
    /// Snapshot of the shortcuts currently in force.
    pub fn new(map: &TerminalShortcutMap) -> Self {
        Self {
            rows: shortcut_rows(map),
            first: 0,
        }
    }

    pub fn rows(&self) -> &[ShortcutRow] {
        &self.rows
    }

    pub fn first(&self) -> usize {
        self.first
    }

    /// Scroll by `delta` rows (negative is up).
    pub fn scroll_by(&mut self, delta: isize) {
        let total = self.rows.len();
        self.scroll(delta, total, SHORTCUT_ROWS_SHOWN);
    }

    /// Move the window of visible rows by `delta`, staying inside `total`.
    pub fn scroll(&mut self, delta: isize, total: usize, visible: usize) {
        let last_first = total.saturating_sub(visible);
        self.first = self.first.saturating_add_signed(delta).min(last_first);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/overlay_shortcuts_tests.rs"]
mod tests;
