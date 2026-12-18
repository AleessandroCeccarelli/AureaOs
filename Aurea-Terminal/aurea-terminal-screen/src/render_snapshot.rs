// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owned immutable cell data for a compositor render pass.
//! No font, pixel, Wayland or GPU concepts belong in this module.

use crate::{Cell, Cursor, TerminalScreen};

/// One terminal row in oldest-first history coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalRenderRow {
    index: usize,
    cells: Vec<Cell>,
    history: bool,
}

impl TerminalRenderRow {
    pub fn index(&self) -> usize {
        self.index
    }
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }
    pub fn is_history(&self) -> bool {
        self.history
    }
    /// Whether a shell prompt starts on this row (OSC 133;A).
    pub fn starts_prompt(&self) -> bool {
        self.cells.iter().any(|cell| cell.prompt_start)
    }
}

/// Detached terminal content prepared for one rendering pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalRenderSnapshot {
    columns: usize,
    history_rows: usize,
    rows: Vec<TerminalRenderRow>,
    cursor: Cursor,
}

impl TerminalRenderSnapshot {
    pub(crate) fn from_screen(screen: &TerminalScreen) -> Self {
        let history_rows = screen.scrollback().len();
        let mut rows = Vec::with_capacity(history_rows + screen.rows());
        for (index, cells) in screen.scrollback().iter().enumerate() {
            rows.push(TerminalRenderRow {
                index,
                cells: cells.to_vec(),
                history: true,
            });
        }
        for row in 0..screen.rows() {
            let start = row * screen.columns();
            let end = start + screen.columns();
            rows.push(TerminalRenderRow {
                index: history_rows + row,
                cells: screen.cells()[start..end].to_vec(),
                history: false,
            });
        }
        Self {
            columns: screen.columns(),
            history_rows,
            rows,
            cursor: screen.cursor(),
        }
    }
    pub fn columns(&self) -> usize {
        self.columns
    }
    pub fn history_rows(&self) -> usize {
        self.history_rows
    }
    pub fn visible_rows(&self) -> usize {
        self.rows.len() - self.history_rows
    }
    pub fn total_rows(&self) -> usize {
        self.rows.len()
    }
    pub fn rows(&self) -> &[TerminalRenderRow] {
        &self.rows
    }
    /// Rows where a prompt starts, oldest first.
    pub fn prompt_rows(&self) -> Vec<usize> {
        self.rows
            .iter()
            .filter(|row| row.starts_prompt())
            .map(TerminalRenderRow::index)
            .collect()
    }

    pub fn row(&self, index: usize) -> Option<&TerminalRenderRow> {
        self.rows.get(index)
    }
    pub fn cursor(&self) -> Cursor {
        self.cursor
    }
    pub fn cursor_history_row(&self) -> usize {
        self.history_rows + self.cursor.row
    }
}

#[cfg(test)]
#[path = "../tests/unit/render_snapshot_tests.rs"]
mod tests;
