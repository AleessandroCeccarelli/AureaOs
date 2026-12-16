// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer-driven selection state: press, drag, release.

use aurea_terminal_screen::{
    SelectionPoint, TerminalScreen, TerminalSelection, select_line, select_word,
};

use crate::input::ClickCount;

/// What a press produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DragStart {
    pub selection: TerminalSelection,
}

/// Tracks whether a selection drag is in progress.
#[derive(Debug, Default)]
pub struct SelectionDrag {
    active: bool,
}

impl SelectionDrag {
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Start a drag at `point`; double and triple clicks select a word or row.
    pub fn press(
        &mut self,
        screen: &TerminalScreen,
        point: SelectionPoint,
        clicks: ClickCount,
    ) -> DragStart {
        self.active = true;
        let selection = match clicks {
            ClickCount::Single => TerminalSelection::collapsed(point),
            ClickCount::Double => select_word(screen, point),
            ClickCount::Triple => select_line(screen, point),
        };
        DragStart { selection }
    }

    /// Move the moving end of an existing selection while dragging.
    pub fn drag(
        &self,
        selection: TerminalSelection,
        point: SelectionPoint,
    ) -> Option<TerminalSelection> {
        if !self.active {
            return None;
        }
        let mut selection = selection;
        selection.set_extent(point);
        Some(selection)
    }

    pub fn release(&mut self) -> bool {
        std::mem::replace(&mut self.active, false)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/view_drag_tests.rs"]
mod tests;
