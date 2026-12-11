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
fn history_cell(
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
mod tests {
    use super::*;
    use aurea_terminal_vt::VtAction;

    fn screen_with_text(rows: usize, columns: usize, text: &str) -> TerminalScreen {
        let mut screen = TerminalScreen::new(rows, columns, 16).unwrap();
        for character in text.chars() {
            if character == '\n' {
                screen.apply(&VtAction::Execute(0x0A));
                screen.apply(&VtAction::Execute(0x0D));
            } else {
                screen.apply(&VtAction::Print(character));
            }
        }
        screen
    }

    #[test]
    fn extracts_forward_and_reverse_selection_identically() {
        let screen = screen_with_text(2, 8, "hello");
        let forward = TerminalSelection::new(SelectionPoint::new(0, 1), SelectionPoint::new(0, 3));
        let reverse = TerminalSelection::new(SelectionPoint::new(0, 3), SelectionPoint::new(0, 1));
        assert_eq!(forward.selected_text(&screen), "ell");
        assert_eq!(reverse.selected_text(&screen), "ell");
    }

    #[test]
    fn preserves_row_breaks_and_trims_trailing_blanks() {
        let screen = screen_with_text(2, 8, "one\ntwo");
        let selection =
            TerminalSelection::new(SelectionPoint::new(0, 0), SelectionPoint::new(1, 7));
        assert_eq!(selection.selected_text(&screen), "one\ntwo");
    }

    #[test]
    fn keeps_wide_grapheme_once() {
        let screen = screen_with_text(1, 8, "界");
        let selection =
            TerminalSelection::new(SelectionPoint::new(0, 0), SelectionPoint::new(0, 1));
        assert_eq!(selection.selected_text(&screen), "界");
    }

    #[test]
    fn selecting_only_a_wide_grapheme_continuation_includes_the_grapheme() {
        let screen = screen_with_text(1, 8, "👍🏽");
        let selection = TerminalSelection::collapsed(SelectionPoint::new(0, 1));
        assert_eq!(selection.selected_text(&screen), "👍🏽");
    }

    #[test]
    fn selection_starting_on_continuation_keeps_wide_grapheme_and_following_text() {
        let screen = screen_with_text(1, 8, "👍🏽x");
        let selection =
            TerminalSelection::new(SelectionPoint::new(0, 1), SelectionPoint::new(0, 2));
        assert_eq!(selection.selected_text(&screen), "👍🏽x");
    }

    #[test]
    fn selects_across_scrollback_and_visible_grid() {
        let screen = screen_with_text(2, 8, "one\ntwo\nthree");
        let selection =
            TerminalSelection::new(SelectionPoint::new(0, 1), SelectionPoint::new(2, 2));
        assert_eq!(selection.selected_history_text(&screen), "ne\ntwo\nthr");
    }

    #[test]
    fn history_selection_normalizes_wide_grapheme_continuation() {
        let screen = screen_with_text(2, 8, "界\nnext");
        let selection = TerminalSelection::collapsed(SelectionPoint::new(0, 1));
        assert_eq!(selection.selected_history_text(&screen), "界");
    }

    #[test]
    fn clamps_coordinates_after_resize() {
        let screen = screen_with_text(1, 4, "test");
        let selection =
            TerminalSelection::new(SelectionPoint::new(99, 99), SelectionPoint::new(99, 99));
        assert_eq!(selection.selected_text(&screen), "t");
    }
}
