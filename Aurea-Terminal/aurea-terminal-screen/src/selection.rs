// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable, renderer-independent linear selection over the visible screen grid.

use crate::{Cell, CellWidth, TerminalScreen};

/// Zero-based position in combined history coordinates: retained scrollback rows first, then visible rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SelectionPoint {
    pub row: usize,
    pub column: usize,
}

impl SelectionPoint {
    pub const fn new(row: usize, column: usize) -> Self {
        Self { row, column }
    }
}

/// A linear selection with an anchor and a moving extent.
///
/// Coordinates are kept independent of renderer objects. The selection is
/// clamped to the current screen dimensions when text is extracted, so a
/// resize cannot cause an out-of-bounds read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalSelection {
    anchor: SelectionPoint,
    extent: SelectionPoint,
}

impl TerminalSelection {
    pub const fn new(anchor: SelectionPoint, extent: SelectionPoint) -> Self {
        Self { anchor, extent }
    }

    pub const fn collapsed(point: SelectionPoint) -> Self {
        Self::new(point, point)
    }

    pub const fn anchor(&self) -> SelectionPoint {
        self.anchor
    }
    pub const fn extent(&self) -> SelectionPoint {
        self.extent
    }

    pub fn set_extent(&mut self, extent: SelectionPoint) {
        self.extent = extent;
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.extent
    }

    /// Extract selected text across retained scrollback and the visible grid.
    /// Coordinates use oldest-first combined history rows.
    pub fn selected_history_text(&self, screen: &TerminalScreen) -> String {
        if screen.rows() == 0 || screen.columns() == 0 {
            return String::new();
        }
        let history_rows = screen.scrollback().len();
        let total_rows = history_rows.saturating_add(screen.rows());
        if total_rows == 0 {
            return String::new();
        }

        let normalize = |mut point: SelectionPoint| {
            point.row = point.row.min(total_rows - 1);
            point.column = point.column.min(screen.columns() - 1);
            if history_cell(screen, history_rows, point.row, point.column)
                .is_some_and(|cell| cell.width == CellWidth::Continuation)
            {
                point.column = point.column.saturating_sub(1);
            }
            point
        };
        let anchor = normalize(self.anchor);
        let extent = normalize(self.extent);
        let (start, end) = if anchor <= extent {
            (anchor, extent)
        } else {
            (extent, anchor)
        };
        let mut output = String::new();
        for row in start.row..=end.row {
            let first = if row == start.row { start.column } else { 0 };
            let last = if row == end.row {
                end.column
            } else {
                screen.columns() - 1
            };
            let mut line = String::new();
            for column in first..=last {
                if let Some(cell) = history_cell(screen, history_rows, row, column)
                    && cell.width != CellWidth::Continuation
                {
                    line.push_str(&cell.text);
                }
            }
            output.push_str(line.trim_end_matches(' '));
            if row != end.row {
                output.push('\n');
            }
        }
        output
    }

    /// Extract selected text in reading order.
    ///
    /// Continuation cells for wide graphemes are skipped, and trailing blank
    /// cells are trimmed per row. Interior spaces and explicit row breaks are
    /// preserved. Clipboard transport and asynchronous Wayland transfer are
    /// intentionally outside this model.
    pub fn selected_text(&self, screen: &TerminalScreen) -> String {
        if screen.rows() == 0 || screen.columns() == 0 {
            return String::new();
        }

        let normalize = |point: SelectionPoint| {
            let mut point = SelectionPoint {
                row: point.row.min(screen.rows() - 1),
                column: point.column.min(screen.columns() - 1),
            };
            if screen
                .cell(point.row, point.column)
                .is_some_and(|cell| cell.width == CellWidth::Continuation)
            {
                point.column = point.column.saturating_sub(1);
            }
            point
        };
        // A pointer may land on either physical column of a wide grapheme.
        // Normalize both endpoints so copy never drops the grapheme.
        let anchor = normalize(self.anchor);
        let extent = normalize(self.extent);
        let (start, end) = if anchor <= extent {
            (anchor, extent)
        } else {
            (extent, anchor)
        };

        let mut output = String::new();
        for row in start.row..=end.row {
            let first = if row == start.row { start.column } else { 0 };
            let last = if row == end.row {
                end.column
            } else {
                screen.columns() - 1
            };
            let mut line = String::new();

            for column in first..=last {
                let Some(cell) = screen.cell(row, column) else {
                    continue;
                };
                if cell.width != CellWidth::Continuation {
                    line.push_str(&cell.text);
                }
            }

            output.push_str(line.trim_end_matches(' '));
            if row != end.row {
                output.push('\n');
            }
        }
        output
    }
}

/// Resolve a cell in oldest-first combined history coordinates.
pub(crate) fn history_cell(
    screen: &TerminalScreen,
    history_rows: usize,
    row: usize,
    column: usize,
) -> Option<&Cell> {
    if row < history_rows {
        screen.scrollback().line(row)?.get(column)
    } else {
        screen.cell(row - history_rows, column)
    }
}

#[cfg(test)]
#[path = "../tests/unit/selection_tests.rs"]
mod tests;
