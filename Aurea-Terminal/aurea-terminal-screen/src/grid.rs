// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Fixed-size terminal grid and primitive cursor/scroll operations.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::grapheme::extends_previous_grapheme;
use crate::{Cell, CellAttributes, CellWidth, Cursor, Scrollback};

/// Hard upper bound to avoid pathological allocations from terminal resize.
pub const MAX_GRID_CELLS: usize = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridError {
    EmptyDimensions,
    GridTooLarge,
}

impl std::fmt::Display for GridError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyDimensions => {
                formatter.write_str("terminal grid dimensions must be non-zero")
            }
            Self::GridTooLarge => {
                formatter.write_str("terminal grid exceeds the configured cell limit")
            }
        }
    }
}

impl std::error::Error for GridError {}

#[derive(Debug, Clone)]
pub(crate) struct Grid {
    rows: usize,
    columns: usize,
    cells: Vec<Cell>,
    pub cursor: Cursor,
    saved_cursor: Cursor,
    pub attributes: CellAttributes,
    pub scrollback: Scrollback,
    wraparound: bool,
    origin_mode: bool,
    scroll_top: usize,
    scroll_bottom: usize,
}

impl Grid {
    pub fn new(rows: usize, columns: usize, scrollback_lines: usize) -> Result<Self, GridError> {
        if rows == 0 || columns == 0 {
            return Err(GridError::EmptyDimensions);
        }
        let count = rows.checked_mul(columns).ok_or(GridError::GridTooLarge)?;
        if count > MAX_GRID_CELLS {
            return Err(GridError::GridTooLarge);
        }
        Ok(Self {
            rows,
            columns,
            cells: vec![Cell::default(); count],
            cursor: Cursor::new(),
            saved_cursor: Cursor::new(),
            attributes: CellAttributes::default(),
            scrollback: Scrollback::new(scrollback_lines),
            wraparound: true,
            origin_mode: false,
            scroll_top: 0,
            scroll_bottom: rows - 1,
        })
    }

    pub fn rows(&self) -> usize {
        self.rows
    }
    pub fn columns(&self) -> usize {
        self.columns
    }
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    fn index(&self, row: usize, column: usize) -> usize {
        row * self.columns + column
    }

    pub fn cell(&self, row: usize, column: usize) -> Option<&Cell> {
        (row < self.rows && column < self.columns).then(|| &self.cells[self.index(row, column)])
    }

    pub fn write_char(&mut self, character: char) {
        let char_width = UnicodeWidthChar::width(character).unwrap_or(1);
        if self
            .previous_cell_column()
            .and_then(|column| self.cell(self.cursor.row, column))
            .is_some_and(|cell| extends_previous_grapheme(&cell.text, character))
        {
            self.append_to_previous(character);
            return;
        }
        if char_width == 0 {
            self.append_to_previous(character);
            return;
        }

        if self.cursor.wrap_pending {
            if self.wraparound {
                self.cursor.column = 0;
                self.line_feed();
            }
            self.cursor.wrap_pending = false;
        }

        let mut encoded = [0_u8; 4];
        let width = UnicodeWidthStr::width(character.encode_utf8(&mut encoded));
        let width = width.clamp(1, 2);
        if width == 2 && self.cursor.column + 1 >= self.columns {
            if self.wraparound {
                self.cursor.column = 0;
                self.line_feed();
            } else {
                return;
            }
        }

        self.clear_wide_at(self.cursor.row, self.cursor.column);
        let index = self.index(self.cursor.row, self.cursor.column);
        self.cells[index] = Cell {
            text: character.to_string(),
            width: if width == 2 {
                CellWidth::Double
            } else {
                CellWidth::Single
            },
            attributes: self.attributes,
        };
        if width == 2 {
            let continuation = self.index(self.cursor.row, self.cursor.column + 1);
            self.cells[continuation] = Cell::continuation(self.attributes);
        }

        if self.cursor.column + width >= self.columns {
            self.cursor.column = self.columns - 1;
            self.cursor.wrap_pending = true;
        } else {
            self.cursor.column += width;
        }
    }

    fn previous_cell_column(&self) -> Option<usize> {
        let candidate = if self.cursor.wrap_pending {
            self.cursor.column
        } else {
            self.cursor.column.checked_sub(1)?
        };
        let cell = self.cell(self.cursor.row, candidate)?;
        if cell.width == CellWidth::Continuation {
            candidate.checked_sub(1)
        } else {
            Some(candidate)
        }
    }

    fn append_to_previous(&mut self, character: char) {
        let Some(column) = self.previous_cell_column() else {
            return;
        };
        let row = self.cursor.row;
        let index = self.index(row, column);
        if self.cells[index].width == CellWidth::Continuation {
            return;
        }

        let old_width = if self.cells[index].width == CellWidth::Double {
            2
        } else {
            1
        };
        self.cells[index].text.push(character);
        let measured = UnicodeWidthStr::width(self.cells[index].text.as_str()).clamp(1, 2);
        let new_width = if measured == 2 { 2 } else { 1 };

        if old_width == 1 && new_width == 2 {
            // A variation selector can turn a text-presentation glyph into a
            // wide emoji after its base character was already placed. At the
            // right edge, move the whole grapheme through the normal scroll
            // path instead of leaving a two-column glyph clipped in one cell.
            if column + 1 >= self.columns {
                if self.cursor.wrap_pending && self.wraparound && self.columns >= 2 {
                    let attributes = self.cells[index].attributes;
                    let text = std::mem::take(&mut self.cells[index].text);
                    self.cells[index] = Cell::blank(attributes);
                    self.cursor.column = 0;
                    self.line_feed();
                    let moved = self.index(self.cursor.row, 0);
                    self.cells[moved] = Cell {
                        text,
                        width: CellWidth::Double,
                        attributes,
                    };
                    let continuation = self.index(self.cursor.row, 1);
                    self.cells[continuation] = Cell::continuation(attributes);
                    if self.columns == 2 {
                        self.cursor.column = 1;
                        self.cursor.wrap_pending = true;
                    } else {
                        self.cursor.column = 2;
                        self.cursor.wrap_pending = false;
                    }
                }
            } else {
                let attributes = self.cells[index].attributes;
                let next_column = column + 1;
                self.clear_wide_at(row, next_column);
                let continuation = self.index(row, next_column);
                self.cells[continuation] = Cell::continuation(attributes);
                if !self.cursor.wrap_pending && self.cursor.column == next_column {
                    if self.cursor.column + 1 >= self.columns {
                        self.cursor.column = self.columns - 1;
                        self.cursor.wrap_pending = true;
                    } else {
                        self.cursor.column += 1;
                    }
                }
                self.cells[index].width = CellWidth::Double;
            }
        } else if old_width == 2 && new_width == 1 {
            if column + 1 < self.columns {
                let continuation = self.index(row, column + 1);
                self.cells[continuation] = Cell::blank(self.attributes);
            }
            self.cells[index].width = CellWidth::Single;
            if self.cursor.wrap_pending && self.cursor.column == self.columns - 1 {
                self.cursor.wrap_pending = false;
                self.cursor.column = column + 1;
            } else if self.cursor.column > column + 1 {
                self.cursor.column -= 1;
            }
        }
    }

    fn clear_wide_at(&mut self, row: usize, column: usize) {
        let index = self.index(row, column);
        if self.cells[index].width == CellWidth::Continuation && column > 0 {
            self.cells[index - 1] = Cell::blank(self.attributes);
        } else if self.cells[index].width == CellWidth::Double && column + 1 < self.columns {
            self.cells[index + 1] = Cell::blank(self.attributes);
        }
    }

    pub fn carriage_return(&mut self) {
        self.cursor.column = 0;
        self.cursor.wrap_pending = false;
    }

    pub fn line_feed(&mut self) {
        self.cursor.wrap_pending = false;
        if self.cursor.row == self.scroll_bottom {
            self.scroll_up(1);
        } else {
            self.cursor.row = (self.cursor.row + 1).min(self.rows - 1);
        }
    }

    pub fn reverse_index(&mut self) {
        if self.cursor.row == self.scroll_top {
            self.scroll_down(1);
        } else {
            self.cursor.row = self.cursor.row.saturating_sub(1);
        }
    }

    pub fn backspace(&mut self) {
        self.cursor.wrap_pending = false;
        self.cursor.column = self.cursor.column.saturating_sub(1);
    }

    pub fn move_cursor(&mut self, row: usize, column: usize) {
        let base = if self.origin_mode { self.scroll_top } else { 0 };
        self.cursor.row = (base + row).min(if self.origin_mode {
            self.scroll_bottom
        } else {
            self.rows - 1
        });
        self.cursor.column = column.min(self.columns - 1);
        self.cursor.wrap_pending = false;
    }

    pub fn move_relative(&mut self, rows: isize, columns: isize) {
        let row = self.cursor.row.saturating_add_signed(rows);
        let column = self.cursor.column.saturating_add_signed(columns);
        self.move_cursor(row, column);
    }

    pub fn save_cursor(&mut self) {
        self.saved_cursor = self.cursor;
    }
    pub fn restore_cursor(&mut self) {
        self.cursor = self.saved_cursor;
        self.cursor.row = self.cursor.row.min(self.rows - 1);
        self.cursor.column = self.cursor.column.min(self.columns - 1);
    }

    pub fn set_scroll_region(&mut self, top: usize, bottom: usize) {
        if top < bottom && bottom < self.rows {
            self.scroll_top = top;
            self.scroll_bottom = bottom;
            self.move_cursor(0, 0);
        }
    }

    pub fn set_origin_mode(&mut self, enabled: bool) {
        self.origin_mode = enabled;
        self.move_cursor(0, 0);
    }

    pub fn set_cursor_visible(&mut self, visible: bool) {
        self.cursor.visible = visible;
    }

    pub fn set_wraparound(&mut self, enabled: bool) {
        self.wraparound = enabled;
        if !enabled {
            self.cursor.wrap_pending = false;
        }
    }

    pub fn scroll_up(&mut self, count: usize) {
        for _ in 0..count.min(self.rows) {
            let columns = self.columns;
            let start = self.scroll_top * columns;
            let end = (self.scroll_top + 1) * columns;
            let insertion = self.scroll_bottom * columns;
            let removed: Vec<Cell> = self.cells.drain(start..end).collect();
            self.cells
                .splice(insertion..insertion, vec![Cell::default(); columns]);
            if self.scroll_top == 0 && self.scroll_bottom == self.rows - 1 {
                self.scrollback.push(removed);
            }
        }
    }

    pub fn scroll_down(&mut self, count: usize) {
        for _ in 0..count.min(self.rows) {
            let start = self.scroll_bottom * self.columns;
            let end = (self.scroll_bottom + 1) * self.columns;
            self.cells.drain(start..end);
            self.cells.splice(
                self.scroll_top * self.columns..self.scroll_top * self.columns,
                vec![Cell::default(); self.columns],
            );
        }
    }

    pub fn erase_line(&mut self, mode: u16) {
        let start = self.index(self.cursor.row, 0);
        let cursor = self.index(self.cursor.row, self.cursor.column);
        let end = start + self.columns;
        match mode {
            1 => {
                for index in start..=cursor {
                    self.cells[index] = Cell::blank(self.attributes);
                }
            }
            2 => {
                for index in start..end {
                    self.cells[index] = Cell::blank(self.attributes);
                }
            }
            _ => {
                for index in cursor..end {
                    self.cells[index] = Cell::blank(self.attributes);
                }
            }
        }
    }

    pub fn erase_display(&mut self, mode: u16) {
        let cursor = self.index(self.cursor.row, self.cursor.column);
        match mode {
            1 => {
                for index in 0..=cursor {
                    self.cells[index] = Cell::blank(self.attributes);
                }
            }
            2 => self.cells.fill(Cell::blank(self.attributes)),
            3 => self.scrollback.clear(),
            _ => {
                for index in cursor..self.cells.len() {
                    self.cells[index] = Cell::blank(self.attributes);
                }
            }
        }
    }

    /// Resize the visible grid while retaining the newest rows.
    ///
    /// Rows removed from the top are appended to scrollback in display order.
    /// Newly added rows are blank and appended at the bottom. Column changes
    /// preserve the left side of each row; text reflow is deliberately left to
    /// a future logical-line model rather than guessed from physical cells.
    pub fn resize(&mut self, rows: usize, columns: usize) -> Result<(), GridError> {
        if rows == 0 || columns == 0 {
            return Err(GridError::EmptyDimensions);
        }
        let count = rows.checked_mul(columns).ok_or(GridError::GridTooLarge)?;
        if count > MAX_GRID_CELLS {
            return Err(GridError::GridTooLarge);
        }

        let removed_rows = self.rows.saturating_sub(rows);
        for row in 0..removed_rows {
            let start = row * self.columns;
            let end = start + self.columns;
            self.scrollback.push(self.cells[start..end].to_vec());
        }

        let retained_rows = rows.min(self.rows);
        let source_start = removed_rows * self.columns;
        let mut next = vec![Cell::default(); count];
        for row in 0..retained_rows {
            let source = source_start + row * self.columns;
            let destination = row * columns;
            let copied_columns = columns.min(self.columns);
            next[destination..destination + copied_columns]
                .clone_from_slice(&self.cells[source..source + copied_columns]);

            // Never leave half of a wide grapheme at a clipped row edge.
            if copied_columns > 0 {
                let edge = destination + copied_columns - 1;
                if next[edge].width == CellWidth::Double {
                    next[edge] = Cell::blank(self.attributes);
                } else if next[edge].width == CellWidth::Continuation {
                    next[edge] = Cell::blank(self.attributes);
                    if copied_columns > 1 {
                        next[edge - 1] = Cell::blank(self.attributes);
                    }
                }
            }
        }

        self.rows = rows;
        self.columns = columns;
        self.cells = next;
        self.cursor.row = self.cursor.row.saturating_sub(removed_rows).min(rows - 1);
        self.cursor.column = self.cursor.column.min(columns - 1);
        self.cursor.wrap_pending = false;
        self.saved_cursor.row = self
            .saved_cursor
            .row
            .saturating_sub(removed_rows)
            .min(rows - 1);
        self.saved_cursor.column = self.saved_cursor.column.min(columns - 1);
        self.saved_cursor.wrap_pending = false;
        self.scroll_top = 0;
        self.scroll_bottom = rows - 1;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.cells.fill(Cell::default());
        self.cursor = Cursor::new();
        self.saved_cursor = Cursor::new();
        self.attributes = CellAttributes::default();
        self.scrollback.clear();
        self.wraparound = true;
        self.origin_mode = false;
        self.scroll_top = 0;
        self.scroll_bottom = self.rows - 1;
    }
}

#[cfg(test)]
mod resize_tests {
    use super::*;
    use crate::CellWidth;

    fn write_line(grid: &mut Grid, text: &str) {
        for character in text.chars() {
            if character == '\n' {
                grid.line_feed();
                grid.carriage_return();
            } else {
                grid.write_char(character);
            }
        }
    }

    fn row_text(grid: &Grid, row: usize) -> String {
        grid.cells[row * grid.columns..(row + 1) * grid.columns]
            .iter()
            .filter(|cell| cell.width != CellWidth::Continuation)
            .map(|cell| cell.text.as_str())
            .collect::<String>()
            .trim_end()
            .to_owned()
    }

    #[test]
    fn emoji_modifier_is_kept_in_one_double_width_cell() {
        let mut grid = Grid::new(1, 8, 0).unwrap();
        write_line(&mut grid, "👍🏽");
        assert_eq!(grid.cell(0, 0).unwrap().text, "👍🏽");
        assert_eq!(grid.cell(0, 0).unwrap().width, CellWidth::Double);
        assert_eq!(grid.cell(0, 1).unwrap().width, CellWidth::Continuation);
        assert_eq!(grid.cursor.column, 2);
    }

    #[test]
    fn flag_and_zwj_family_are_single_grapheme_cells() {
        let mut grid = Grid::new(2, 12, 0).unwrap();
        write_line(&mut grid, "🇮🇹");
        assert_eq!(grid.cell(0, 0).unwrap().text, "🇮🇹");
        assert_eq!(grid.cell(0, 0).unwrap().width, CellWidth::Double);
        write_line(&mut grid, "\n👨‍👩‍👧‍👦");
        assert_eq!(grid.cell(1, 0).unwrap().text, "👨‍👩‍👧‍👦");
        assert_eq!(grid.cell(1, 0).unwrap().width, CellWidth::Double);
        assert_eq!(grid.cell(1, 1).unwrap().width, CellWidth::Continuation);
    }

    #[test]
    fn variation_selector_expands_cell_and_reserves_continuation() {
        let mut grid = Grid::new(1, 6, 0).unwrap();
        write_line(&mut grid, "✈️");
        assert_eq!(grid.cell(0, 0).unwrap().text, "✈️");
        assert_eq!(grid.cell(0, 0).unwrap().width, CellWidth::Double);
        assert_eq!(grid.cell(0, 1).unwrap().width, CellWidth::Continuation);
        assert_eq!(grid.cursor.column, 2);
    }

    #[test]
    fn variation_selector_preserves_original_cell_attributes() {
        let mut grid = Grid::new(1, 6, 0).unwrap();
        grid.attributes.bold = true;
        grid.write_char('✈');
        grid.attributes.bold = false;
        grid.write_char('\u{FE0F}');
        assert!(grid.cell(0, 0).unwrap().attributes.bold);
        assert!(grid.cell(0, 1).unwrap().attributes.bold);
    }

    #[test]
    fn emoji_widening_clears_an_overlapped_wide_grapheme_completely() {
        let mut grid = Grid::new(1, 8, 0).unwrap();
        grid.write_char('✈');
        grid.write_char('界');
        grid.move_cursor(0, 0);
        grid.write_char('✈');
        grid.write_char('\u{FE0F}');
        assert_eq!(grid.cell(0, 0).unwrap().width, CellWidth::Double);
        assert_eq!(grid.cell(0, 1).unwrap().width, CellWidth::Continuation);
        assert_eq!(grid.cell(0, 2).unwrap().text, " ");
        assert_eq!(grid.cell(0, 3).unwrap().text, " ");
    }

    #[test]
    fn emoji_widening_at_right_edge_wraps_the_complete_grapheme() {
        let mut grid = Grid::new(2, 4, 4).unwrap();
        write_line(&mut grid, "abc✈️");
        assert_eq!(grid.cell(0, 3).unwrap().text, " ");
        assert_eq!(grid.cell(1, 0).unwrap().text, "✈️");
        assert_eq!(grid.cell(1, 0).unwrap().width, CellWidth::Double);
        assert_eq!(grid.cell(1, 1).unwrap().width, CellWidth::Continuation);
    }

    #[test]
    fn shrinking_height_moves_removed_top_rows_into_scrollback() {
        let mut grid = Grid::new(4, 8, 8).unwrap();
        write_line(&mut grid, "one\ntwo\nthree\nfour");
        grid.resize(2, 8).unwrap();
        assert_eq!(grid.scrollback.to_text(), "one\ntwo");
        assert_eq!(row_text(&grid, 0), "three");
        assert_eq!(row_text(&grid, 1), "four");
    }

    #[test]
    fn growing_height_preserves_existing_rows_and_adds_blank_rows() {
        let mut grid = Grid::new(2, 8, 8).unwrap();
        write_line(&mut grid, "one\ntwo");
        grid.resize(4, 8).unwrap();
        assert_eq!(row_text(&grid, 0), "one");
        assert_eq!(row_text(&grid, 1), "two");
        assert_eq!(row_text(&grid, 2), "");
        assert_eq!(row_text(&grid, 3), "");
    }

    #[test]
    fn shrinking_width_does_not_leave_half_a_wide_grapheme() {
        let mut grid = Grid::new(1, 4, 0).unwrap();
        grid.write_char('界');
        grid.resize(1, 1).unwrap();
        assert_eq!(grid.cell(0, 0).unwrap().text, " ");
        assert_eq!(grid.cell(0, 0).unwrap().width, CellWidth::Single);
    }

    #[test]
    fn resize_keeps_cursor_on_the_retained_content() {
        let mut grid = Grid::new(4, 8, 8).unwrap();
        write_line(&mut grid, "one\ntwo\nthree\nfour");
        grid.move_cursor(3, 2);
        grid.resize(2, 8).unwrap();
        assert_eq!(grid.cursor.row, 1);
        assert_eq!(grid.cursor.column, 2);
    }

    #[test]
    fn invalid_resize_does_not_mutate_grid_or_scrollback() {
        let mut grid = Grid::new(2, 8, 8).unwrap();
        write_line(&mut grid, "keep");
        let before = grid.cells.clone();
        assert_eq!(grid.resize(0, 8), Err(GridError::EmptyDimensions));
        assert_eq!(grid.resize(usize::MAX, 2), Err(GridError::GridTooLarge));
        assert_eq!(grid.cells, before);
        assert!(grid.scrollback.is_empty());
    }
}
