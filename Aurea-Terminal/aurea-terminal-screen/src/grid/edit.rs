// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Line and character editing: IL, DL, ICH, DCH and ECH.
//!
//! Every operation keeps wide graphemes consistent: a double-width cell is
//! always followed by its continuation cell, and a continuation never starts
//! a row or follows a non-double cell.

use std::iter::repeat_n;

use super::Grid;
use crate::{Cell, CellWidth};

impl Grid {
    /// Insert `count` blank lines at the cursor row inside the scroll region.
    ///
    /// Rows pushed past the bottom margin are discarded. Does nothing when the
    /// cursor is outside the scroll region.
    pub fn insert_lines(&mut self, count: usize) {
        if self.cursor.row < self.scroll_top || self.cursor.row > self.scroll_bottom {
            return;
        }
        let count = count.min(self.scroll_bottom - self.cursor.row + 1);
        let columns = self.columns;
        let region_end = (self.scroll_bottom + 1) * columns;
        self.cells.drain(region_end - count * columns..region_end);
        let insertion = self.cursor.row * columns;
        let blank = Cell::blank(self.attributes);
        self.cells
            .splice(insertion..insertion, repeat_n(blank, count * columns));
        self.cursor.column = 0;
        self.cursor.wrap_pending = false;
    }

    /// Delete `count` lines at the cursor row inside the scroll region.
    ///
    /// Blank lines appear at the bottom margin. Does nothing when the cursor
    /// is outside the scroll region.
    pub fn delete_lines(&mut self, count: usize) {
        if self.cursor.row < self.scroll_top || self.cursor.row > self.scroll_bottom {
            return;
        }
        let count = count.min(self.scroll_bottom - self.cursor.row + 1);
        let columns = self.columns;
        let start = self.cursor.row * columns;
        self.cells.drain(start..start + count * columns);
        let insertion = (self.scroll_bottom + 1 - count) * columns;
        let blank = Cell::blank(self.attributes);
        self.cells
            .splice(insertion..insertion, repeat_n(blank, count * columns));
        self.cursor.column = 0;
        self.cursor.wrap_pending = false;
    }

    /// Insert `count` blank cells at the cursor, shifting the rest of the row right.
    pub fn insert_chars(&mut self, count: usize) {
        let (row, column, columns) = (self.cursor.row, self.cursor.column, self.columns);
        let count = count.min(columns - column);
        if count == 0 {
            return;
        }
        let start = row * columns + column;
        let end = (row + 1) * columns;
        self.cells.drain(end - count..end);
        let blank = Cell::blank(self.attributes);
        self.cells.splice(start..start, repeat_n(blank, count));
        self.repair_wide_row(row);
        self.cursor.wrap_pending = false;
    }

    /// Delete `count` cells at the cursor, shifting the rest of the row left.
    pub fn delete_chars(&mut self, count: usize) {
        let (row, column, columns) = (self.cursor.row, self.cursor.column, self.columns);
        let count = count.min(columns - column);
        if count == 0 {
            return;
        }
        let start = row * columns + column;
        let end = (row + 1) * columns;
        self.cells.drain(start..start + count);
        let blank = Cell::blank(self.attributes);
        self.cells
            .splice(end - count..end - count, repeat_n(blank, count));
        self.repair_wide_row(row);
        self.cursor.wrap_pending = false;
    }

    /// Blank `count` cells starting at the cursor without moving the cursor.
    pub fn erase_chars(&mut self, count: usize) {
        let (row, column, columns) = (self.cursor.row, self.cursor.column, self.columns);
        let count = count.min(columns - column);
        let start = row * columns + column;
        for index in start..start + count {
            self.cells[index] = Cell::blank(self.attributes);
        }
        self.repair_wide_row(row);
        self.cursor.wrap_pending = false;
    }

    /// Blank any half of a wide grapheme left behind by an edit in `row`.
    fn repair_wide_row(&mut self, row: usize) {
        let columns = self.columns;
        let base = row * columns;
        for column in 0..columns {
            let index = base + column;
            let broken = match self.cells[index].width {
                CellWidth::Double => {
                    column + 1 >= columns || self.cells[index + 1].width != CellWidth::Continuation
                }
                CellWidth::Continuation => {
                    column == 0 || self.cells[index - 1].width != CellWidth::Double
                }
                CellWidth::Single => false,
            };
            if broken {
                self.cells[index] = Cell::blank(self.attributes);
            }
        }
    }
}
