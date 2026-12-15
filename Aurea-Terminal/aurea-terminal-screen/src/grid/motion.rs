// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Cursor motion that must respect margins and origin mode.

use super::Grid;

impl Grid {
    /// Move the cursor relative to its current position.
    ///
    /// Vertical motion stops at the scroll-region margins when origin mode is
    /// active; otherwise it stops at the screen edges. The column is clamped to
    /// the screen. Origin offsets are never applied twice.
    pub fn move_relative(&mut self, rows: isize, columns: isize) {
        let (top, bottom) = if self.origin_mode {
            (self.scroll_top, self.scroll_bottom)
        } else {
            (0, self.rows - 1)
        };
        let row = self.cursor.row.saturating_add_signed(rows);
        self.cursor.row = row.clamp(top, bottom);
        let column = self.cursor.column.saturating_add_signed(columns);
        self.cursor.column = column.min(self.columns - 1);
        self.cursor.wrap_pending = false;
    }

    /// Set the cursor column without touching the row (CHA, HPA, tabs).
    pub fn set_column(&mut self, column: usize) {
        self.cursor.column = column.min(self.columns - 1);
        self.cursor.wrap_pending = false;
    }
}
