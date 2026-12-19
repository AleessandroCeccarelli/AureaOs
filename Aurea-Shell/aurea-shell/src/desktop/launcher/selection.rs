// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard selection over result identifiers supplied by a search provider.

/// Selection state for the current launcher result snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LauncherSelection {
    result_ids: Vec<String>,
    selected_index: Option<usize>,
}

impl LauncherSelection {
    pub fn result_ids(&self) -> &[String] {
        &self.result_ids
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    pub fn selected_id(&self) -> Option<&str> {
        self.selected_index
            .and_then(|index| self.result_ids.get(index))
            .map(String::as_str)
    }

    /// Replaces the result snapshot, discarding blank and duplicate IDs.
    /// Selection starts at the first available result.
    pub(super) fn replace_results(&mut self, result_ids: impl IntoIterator<Item = String>) {
        self.result_ids.clear();
        for id in result_ids {
            if !id.trim().is_empty() && !self.result_ids.contains(&id) {
                self.result_ids.push(id);
            }
        }
        self.selected_index = (!self.result_ids.is_empty()).then_some(0);
    }

    pub fn select_first(&mut self) {
        self.selected_index = (!self.result_ids.is_empty()).then_some(0);
    }

    pub fn select_last(&mut self) {
        self.selected_index = self.result_ids.len().checked_sub(1);
    }

    /// Moves down one result, wrapping from the final result to the first.
    pub fn select_next(&mut self) {
        if self.result_ids.is_empty() {
            self.selected_index = None;
            return;
        }
        self.selected_index = Some(match self.selected_index {
            Some(index) if index + 1 < self.result_ids.len() => index + 1,
            _ => 0,
        });
    }

    /// Moves up one result, wrapping from the first result to the final one.
    pub fn select_previous(&mut self) {
        if self.result_ids.is_empty() {
            self.selected_index = None;
            return;
        }
        self.selected_index = Some(match self.selected_index {
            Some(index) if index > 0 && index < self.result_ids.len() => index - 1,
            _ => self.result_ids.len() - 1,
        });
    }

    pub(super) fn clear(&mut self) {
        self.result_ids.clear();
        self.selected_index = None;
    }
}
