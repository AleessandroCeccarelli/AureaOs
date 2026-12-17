// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal overlays
// Copyright (C) 2026 Alessandro Ceccarelli

//! Command palette state: query, filtering and selection.

use aurea_terminal_runtime::TerminalCommand;

use super::catalog::{PaletteEntry, palette_entries};
use super::fuzzy::fuzzy_score;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaletteState {
    query: String,
    selected: usize,
}

impl PaletteState {
    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Entries matching the query, best first.
    pub fn entries(&self) -> Vec<PaletteEntry> {
        let mut scored: Vec<(i32, PaletteEntry)> = palette_entries()
            .into_iter()
            .filter_map(|entry| fuzzy_score(&self.query, entry.label).map(|s| (s, entry)))
            .collect();
        scored.sort_by_key(|&(score, _)| std::cmp::Reverse(score));
        scored.into_iter().map(|(_, entry)| entry).collect()
    }

    pub fn push_text(&mut self, text: &str) {
        self.query.push_str(text);
        self.selected = 0;
    }

    pub fn backspace(&mut self) {
        self.query.pop();
        self.selected = 0;
    }

    pub fn move_selection(&mut self, delta: isize) {
        let count = self.entries().len();
        if count == 0 {
            self.selected = 0;
            return;
        }
        self.selected = (self.selected as isize + delta).rem_euclid(count as isize) as usize;
    }

    pub fn accept(&self) -> Option<TerminalCommand> {
        self.entries().get(self.selected).map(|entry| entry.command)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/overlay_palette_tests.rs"]
mod tests;
