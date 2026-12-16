// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Word and line selection used by double and triple click.
//!
//! Points use combined history coordinates (retained scrollback first, then
//! the visible grid), so expansion works anywhere in the retained history.

use crate::selection::history_cell;
use crate::{CellWidth, SelectionPoint, TerminalScreen, TerminalSelection};

/// Characters that stay inside a word besides letters and digits.
const WORD_EXTRA: &[char] = &['_', '-', '.', '/', '~', ':', '@', '%', '+', '='];

fn total_rows(screen: &TerminalScreen) -> usize {
    screen.scrollback().len() + screen.rows()
}

fn cell_text(screen: &TerminalScreen, row: usize, column: usize) -> Option<&str> {
    history_cell(screen, screen.scrollback().len(), row, column).map(|cell| cell.text.as_str())
}

fn is_word_cell(screen: &TerminalScreen, row: usize, column: usize) -> bool {
    let Some(text) = cell_text(screen, row, column) else {
        return false;
    };
    text.chars()
        .next()
        .is_some_and(|ch| ch.is_alphanumeric() || WORD_EXTRA.contains(&ch))
}

/// Select the word under `point`; on whitespace, select the whitespace run.
pub fn select_word(screen: &TerminalScreen, point: SelectionPoint) -> TerminalSelection {
    let rows = total_rows(screen);
    let columns = screen.columns();
    if rows == 0 || columns == 0 {
        return TerminalSelection::collapsed(point);
    }
    let row = point.row.min(rows - 1);
    let mut column = point.column.min(columns - 1);
    // Land on the leading cell of a wide grapheme.
    if history_cell(screen, screen.scrollback().len(), row, column)
        .is_some_and(|cell| cell.width == CellWidth::Continuation)
    {
        column = column.saturating_sub(1);
    }
    let class = is_word_cell(screen, row, column);
    let mut start = column;
    while start > 0 && is_word_cell(screen, row, start - 1) == class {
        start -= 1;
    }
    let mut end = column;
    while end + 1 < columns && is_word_cell(screen, row, end + 1) == class {
        end += 1;
    }
    TerminalSelection::new(
        SelectionPoint::new(row, start),
        SelectionPoint::new(row, end),
    )
}

/// Select the complete row under `point`.
pub fn select_line(screen: &TerminalScreen, point: SelectionPoint) -> TerminalSelection {
    let rows = total_rows(screen);
    let columns = screen.columns();
    if rows == 0 || columns == 0 {
        return TerminalSelection::collapsed(point);
    }
    let row = point.row.min(rows - 1);
    TerminalSelection::new(
        SelectionPoint::new(row, 0),
        SelectionPoint::new(row, columns - 1),
    )
}

#[cfg(test)]
#[path = "../tests/unit/selection_expand_tests.rs"]
mod selection_expand_tests;
