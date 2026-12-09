// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::TerminalSize;

/// Terminal palette color. Indexed colors are resolved by the renderer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TerminalColor {
    Default,
    Indexed(u8),
    Rgb(u8, u8, u8),
}

/// Rendition state attached to a cell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CellStyle {
    pub foreground: TerminalColor,
    pub background: TerminalColor,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub inverse: bool,
}

impl Default for CellStyle {
    fn default() -> Self {
        Self {
            foreground: TerminalColor::Default,
            background: TerminalColor::Default,
            bold: false,
            italic: false,
            underline: false,
            inverse: false,
        }
    }
}

/// A Unicode scalar and its terminal rendition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cell {
    pub character: char,
    pub style: CellStyle,
}

impl Default for Cell {
    fn default() -> Self { Self { character: ' ', style: CellStyle::default() } }
}

/// Bounded in-memory screen grid. It intentionally contains no renderer types.
#[derive(Clone, Debug)]
pub struct TerminalScreen {
    columns: usize,
    rows: usize,
    cells: Vec<Cell>,
    cursor_column: usize,
    cursor_row: usize,
    saved_cursor: (usize, usize),
    style: CellStyle,
    scrollback: Vec<Vec<Cell>>,
    scrollback_limit: usize,
}

impl TerminalScreen {
    pub fn new(size: TerminalSize, scrollback_limit: usize) -> Self {
        let columns = size.columns() as usize;
        let rows = size.rows() as usize;
        Self {
            columns, rows, cells: vec![Cell::default(); columns * rows],
            cursor_column: 0, cursor_row: 0, saved_cursor: (0, 0),
            style: CellStyle::default(), scrollback: Vec::new(), scrollback_limit,
        }
    }

    pub fn columns(&self) -> usize { self.columns }
    pub fn rows(&self) -> usize { self.rows }
    pub fn cursor(&self) -> (usize, usize) { (self.cursor_column, self.cursor_row) }
    pub fn cell(&self, column: usize, row: usize) -> Option<&Cell> {
        if column >= self.columns || row >= self.rows { return None; }
        self.cells.get(row * self.columns + column)
    }
    pub fn scrollback_len(&self) -> usize { self.scrollback.len() }

    pub fn resize(&mut self, size: TerminalSize) {
        let columns = size.columns() as usize;
        let rows = size.rows() as usize;
        let mut next = vec![Cell::default(); columns * rows];
        for row in 0..rows.min(self.rows) {
            for column in 0..columns.min(self.columns) {
                next[row * columns + column] = self.cells[row * self.columns + column].clone();
            }
        }
        self.cells = next;
        self.columns = columns;
        self.rows = rows;
        self.cursor_column = self.cursor_column.min(columns.saturating_sub(1));
        self.cursor_row = self.cursor_row.min(rows.saturating_sub(1));
    }

    /// Feed decoded Unicode text into the visible grid. Control-sequence
    /// parsing is a separate layer so UTF-8 decoding never corrupts cells.
    pub fn put_char(&mut self, character: char) {
        match character {
            '\r' => self.cursor_column = 0,
            '\n' => self.line_feed(),
            '\u{8}' => self.cursor_column = self.cursor_column.saturating_sub(1),
            '\t' => {
                let next = ((self.cursor_column / 8) + 1) * 8;
                self.cursor_column = next.min(self.columns.saturating_sub(1));
            }
            character if !character.is_control() => {
                if self.cursor_column >= self.columns { self.line_feed(); self.cursor_column = 0; }
                let index = self.cursor_row * self.columns + self.cursor_column;
                self.cells[index] = Cell { character, style: self.style };
                self.cursor_column += 1;
            }
            _ => {}
        }
    }

    pub fn carriage_return(&mut self) { self.cursor_column = 0; }
    /// Move down one row without changing the horizontal cursor position.\n    pub fn line_feed(&mut self) { self.index_down(); }

    pub fn move_cursor(&mut self, row: usize, column: usize) {
        self.cursor_row = row.min(self.rows.saturating_sub(1));
        self.cursor_column = column.min(self.columns.saturating_sub(1));
    }

    pub fn save_cursor(&mut self) { self.saved_cursor = (self.cursor_column, self.cursor_row); }
    pub fn restore_cursor(&mut self) { self.move_cursor(self.saved_cursor.1, self.saved_cursor.0); }

    pub fn clear_screen(&mut self) {
        self.cells.fill(Cell::default());
        self.move_cursor(0, 0);
    }

    pub fn clear_line_from_cursor(&mut self) {
        let start = self.cursor_row * self.columns + self.cursor_column;
        let end = (self.cursor_row + 1) * self.columns;
        self.cells[start..end].fill(Cell::default());
    }

    pub fn erase_line(&mut self, mode: usize) {
        let start = self.cursor_row * self.columns;
        let cursor = start + self.cursor_column;
        let end = start + self.columns;
        match mode {
            0 => self.cells[cursor..end].fill(Cell::default()),
            1 => self.cells[start..=cursor].fill(Cell::default()),
            2 => self.cells[start..end].fill(Cell::default()),
            _ => {}
        }
    }

    pub fn erase_display(&mut self, mode: usize) {
        let cursor = self.cursor_row * self.columns + self.cursor_column;
        match mode {
            0 => self.cells[cursor..].fill(Cell::default()),
            1 => self.cells[..=cursor].fill(Cell::default()),
            2 => self.cells.fill(Cell::default()),\n            3 => { self.cells.fill(Cell::default()); self.scrollback.clear(); },
            _ => {}
        }
    }

    pub fn reverse_index(&mut self) {
        if self.cursor_row == 0 {
            self.cells.copy_within(0..self.cells.len().saturating_sub(self.columns), self.columns);
            self.cells[..self.columns].fill(Cell::default());
        } else {
            self.cursor_row -= 1;
        }
    }

    pub fn reset(&mut self) {
        self.clear_screen();
        self.style = CellStyle::default();
        self.saved_cursor = (0, 0);
    }

    pub fn set_style(&mut self, style: CellStyle) { self.style = style; }
    pub fn style(&self) -> CellStyle { self.style }

    fn scroll_if_needed(&mut self) {
        self.cursor_column = 0;
        if self.cursor_row + 1 < self.rows {
            self.cursor_row += 1;
            return;
        }
        if self.rows == 0 { return; }
        let first = self.cells[..self.columns].to_vec();
        if self.scrollback_limit > 0 {
            self.scrollback.push(first);
            if self.scrollback.len() > self.scrollback_limit {
                self.scrollback.remove(0);
            }
        }
        self.cells.copy_within(self.columns.., 0);
        let start = (self.rows - 1) * self.columns;
        self.cells[start..].fill(Cell::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TerminalSize;

    fn screen() -> TerminalScreen {
        TerminalScreen::new(TerminalSize::new(8, 3, 0, 0).unwrap(), 4)
    }

    #[test]
    fn line_feed_preserves_horizontal_cursor_position() {
        let mut screen = screen();
        screen.move_cursor(0, 5);
        screen.line_feed();
        assert_eq!(screen.cursor(), (5, 1));
    }

    #[test]
    fn erase_display_keeps_cursor_position() {
        let mut screen = screen();
        screen.move_cursor(1, 3);
        screen.put_char('x');
        screen.move_cursor(1, 3);
        screen.erase_display(2);
        assert_eq!(screen.cursor(), (3, 1));
        assert_eq!(screen.cell(3, 1).unwrap().character, ' ');
    }

    #[test]
    fn erase_display_mode_three_also_clears_scrollback() {
        let mut screen = screen();
        for _ in 0..5 { screen.line_feed(); }
        assert!(screen.scrollback_len() > 0);
        screen.erase_display(3);
        assert_eq!(screen.scrollback_len(), 0);
    }
}
