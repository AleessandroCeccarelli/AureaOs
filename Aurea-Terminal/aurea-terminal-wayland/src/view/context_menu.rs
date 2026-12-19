// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Right-click menu over the terminal output.

use super::TerminalView;
use crate::dropdown::{DropdownSource, DropdownState, context_entries};

impl TerminalView {
    /// Whether the active tab has a non-empty selection.
    pub(super) fn has_selection(&self) -> bool {
        self.app
            .active_session_id()
            .and_then(|id| self.app.selection(id))
            .is_some_and(|selection| !selection.is_empty())
    }

    /// Open the menu with its corner at the pointer, kept inside the window.
    pub(super) fn open_context_menu(&mut self, x: f64, y: f64) {
        let entries = context_entries(self.has_selection(), self.app.shortcuts());
        let layout = self.painter.dropdown_layout(&entries, (0, 0));
        let max_x = self.width.saturating_sub(layout.width);
        let max_y = self.height.saturating_sub(layout.height);
        self.dropdown = Some(DropdownState {
            source: DropdownSource::Context {
                x: (x.max(0.0) as u32).min(max_x),
                y: (y.max(0.0) as u32).min(max_y),
            },
            hovered: None,
        });
        self.dirty = true;
    }
}
