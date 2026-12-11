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
mod tests {
    use crate::{CellWidth, TerminalScreen};
    use aurea_terminal_vt::VtAction;
    fn print(screen: &mut TerminalScreen, text: &str) {
        for character in text.chars() {
            screen.apply(&VtAction::Print(character));
        }
    }
    #[test]
    fn snapshot_orders_scrollback_before_visible_rows() {
        let mut screen = TerminalScreen::new(2, 5, 4).unwrap();
        print(&mut screen, "one");
        screen.apply(&VtAction::Execute(0x0D));
        screen.apply(&VtAction::Execute(0x0A));
        print(&mut screen, "two");
        screen.apply(&VtAction::Execute(0x0D));
        screen.apply(&VtAction::Execute(0x0A));
        print(&mut screen, "tri");
        let snapshot = screen.render_snapshot();
        assert_eq!(snapshot.history_rows(), 1);
        assert_eq!(snapshot.visible_rows(), 2);
        assert_eq!(snapshot.total_rows(), 3);
        assert!(snapshot.row(0).unwrap().is_history());
        assert!(!snapshot.row(1).unwrap().is_history());
        assert_eq!(snapshot.row(0).unwrap().index(), 0);
    }
    #[test]
    fn snapshot_preserves_wide_grapheme_and_attributes() {
        let mut screen = TerminalScreen::new(2, 6, 2).unwrap();
        print(&mut screen, "界");
        let snapshot = screen.render_snapshot();
        let row = snapshot.row(snapshot.history_rows()).unwrap();
        assert_eq!(row.cells()[0].text, "界");
        assert_eq!(row.cells()[0].width, CellWidth::Double);
        assert_eq!(row.cells()[1].width, CellWidth::Continuation);
        assert_eq!(row.cells()[0].attributes, row.cells()[1].attributes);
    }
    #[test]
    fn snapshot_is_detached_from_later_screen_mutations() {
        let mut screen = TerminalScreen::new(1, 4, 0).unwrap();
        print(&mut screen, "old");
        let snapshot = screen.render_snapshot();
        screen.reset();
        assert_eq!(snapshot.row(0).unwrap().cells()[0].text, "o");
        assert_eq!(screen.cell(0, 0).unwrap().text, " ");
    }
    #[test]
    fn cursor_uses_combined_history_coordinates() {
        let mut screen = TerminalScreen::new(2, 4, 4).unwrap();
        print(&mut screen, "one");
        screen.apply(&VtAction::Execute(0x0D));
        screen.apply(&VtAction::Execute(0x0A));
        print(&mut screen, "two");
        screen.apply(&VtAction::Execute(0x0D));
        screen.apply(&VtAction::Execute(0x0A));
        let snapshot = screen.render_snapshot();
        assert_eq!(snapshot.cursor_history_row(), snapshot.history_rows() + 1);
    }
}
