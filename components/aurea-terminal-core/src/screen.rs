// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::TerminalSize;
use unicode_segmentation::UnicodeSegmentation;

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

/// A grapheme cluster occupying one or two terminal columns.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cell {
    pub character: char,
    pub style: CellStyle,
}

impl Default for Cell {
    fn default() -> Self { Self { grapheme: String::from(" "), width: 1, continuation: false, style: CellStyle::default() } }
}


/// Conservative terminal width for common East Asian and emoji ranges.
fn terminal_column_width(character: char) -> usize {
    let code = character as u32;
    if matches!(code,
        0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05BD |
        0x05BF..=0x05BF | 0x05C1..=0x05C2 | 0x0610..=0x061A |
        0x064B..=0x065F | 0x0670..=0x0670 | 0x06D6..=0x06ED |
        0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF |
        0xFE00..=0xFE0F | 0xFE20..=0xFE2F | 0xE0100..=0xE01EF |
        0x1F3FB..=0x1F3FF | 0x200D..=0x200D
    ) { return 0; }
    if matches!(code,
        0x1100..=0x115F | 0x2329..=0x232A | 0x2E80..=0xA4CF |
        0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE10..=0xFE19 |
        0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 |
        0x1F000..=0x1FAFF | 0x20000..=0x3FFFD
    ) { 2 } else { 1 }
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
    #[test]
    fn combining_mark_is_kept_in_the_previous_grapheme() {
        let mut screen = screen();
        screen.put_char('e');
        screen.put_char('\u{301}');
        assert_eq!(screen.cell(0, 0).unwrap().grapheme, "e\u{301}");
        assert_eq!(screen.cursor(), (1, 0));
    }

    #[test]
    fn wide_cjk_character_occupies_two_columns() {
        let mut screen = screen();
        screen.put_char('界');
        assert_eq!(screen.cell(0, 0).unwrap().width, 2);
        assert!(screen.cell(1, 0).unwrap().continuation);
        assert_eq!(screen.cursor(), (2, 0));
    }

    #[test]
    fn emoji_modifier_joins_base_grapheme() {
        let mut screen = screen();
        screen.put_char('👍');
        screen.put_char('🏻');
        assert_eq!(screen.cell(0, 0).unwrap().grapheme, "👍🏻");
        assert_eq!(screen.cursor(), (2, 0));
    }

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
            character if !character.is_control() => self.write_grapheme_part(character),
            _ => {}
        }
    }

    fn write_grapheme_part(&mut self, character: char) {
        if self.cursor_column > 0 {
            let mut base_column = self.cursor_column - 1;
            let mut index = self.cursor_row * self.columns + base_column;
            if self.cells[index].continuation && base_column > 0 {
                base_column -= 1;
                index = self.cursor_row * self.columns + base_column;
            }
            let mut candidate = self.cells[index].grapheme.clone();
            candidate.push(character);
            if UnicodeSegmentation::graphemes(candidate.as_str(), true).count() == 1
                && self.cells[index].grapheme != " "
            {
                self.cells[index].grapheme = candidate;
                return;
            }
        }

        let width = terminal_column_width(character);
        if width == 0 {
            return;
        }
        if self.cursor_column + width > self.columns {
            self.line_feed();
            self.cursor_column = 0;
        }
        let index = self.cursor_row * self.columns + self.cursor_column;
        self.cells[index] = Cell {
            grapheme: character.to_string(),
            width: width as u8,
            continuation: false,
            style: self.style,
        };
        if width == 2 && self.cursor_column + 1 < self.columns {
            self.cells[index + 1] = Cell {
                grapheme: String::new(),
                width: 0,
                continuation: true,
                style: self.style,
            };
        }
        self.cursor_column += width;
    }

