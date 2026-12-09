// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::TerminalSize;
use std::collections::VecDeque;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TerminalColor {
    Default,
    Indexed(u8),
    Rgb(u8, u8, u8),
}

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
    pub grapheme: String,
    pub width: u8,
    pub continuation: bool,
    pub style: CellStyle,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            grapheme: String::from(" "),
            width: 1,
            continuation: false,
            style: CellStyle::default(),
        }
    }
}

/// Width of a terminal grapheme, with terminal conventions for emoji clusters.
fn terminal_grapheme_width(grapheme: &str) -> usize {
    let regional_indicators = grapheme.chars()
        .filter(|character| matches!(*character as u32, 0x1F1E6..=0x1F1FF))
        .count();
    let width = if grapheme.contains('\u{200d}')
        || grapheme.contains('\u{fe0f}')
        || regional_indicators >= 2
    {
        2
    } else {
        UnicodeWidthStr::width(grapheme)
    };
    width.clamp(1, 2)
}

/// Bounded in-memory screen grid. No renderer or toolkit types cross this boundary.
#[derive(Clone, Debug)]
pub struct TerminalScreen {
    columns: usize,
    rows: usize,
    cells: Vec<Cell>,
    cursor_column: usize,
    cursor_row: usize,
    saved_cursor: (usize, usize),
    style: CellStyle,
    scrollback: VecDeque<Vec<Cell>>,
    scrollback_limit: usize,
    auto_wrap: bool,
}

impl TerminalScreen {
    pub fn new(size: TerminalSize, scrollback_limit: usize) -> Self {
        let columns = size.columns() as usize;
        let rows = size.rows() as usize;
        Self {
            columns,
            rows,
            cells: vec![Cell::default(); columns * rows],
            cursor_column: 0,
            cursor_row: 0,
            saved_cursor: (0, 0),
            style: CellStyle::default(),
            scrollback: VecDeque::new(),
            scrollback_limit,
            auto_wrap: true,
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

    pub fn scrollback_line(&self, index: usize) -> Option<&[Cell]> {
        self.scrollback.get(index).map(Vec::as_slice)
    }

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
        self.normalize_wide_cells();
        self.cursor_column = self.cursor_column.min(columns.saturating_sub(1));
        self.cursor_row = self.cursor_row.min(rows.saturating_sub(1));
    }

    pub fn set_auto_wrap(&mut self, enabled: bool) {
        self.auto_wrap = enabled;
    }

    pub fn put_char(&mut self, character: char) {
        match character {
            '\r' => self.carriage_return(),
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
            if self.cells[index].grapheme != " "
                && UnicodeSegmentation::graphemes(candidate.as_str(), true).count() == 1
            {
                let previous_width = self.cells[index].width as usize;
                let mut next_width = terminal_grapheme_width(&candidate);
                if base_column + next_width > self.columns {
                    next_width = 1;
                }
                self.cells[index].grapheme = candidate;
                self.cells[index].width = next_width as u8;
                if next_width > previous_width && base_column + 1 < self.columns {
                    self.clear_overlapping_grapheme(base_column + 1, self.cursor_row);
                    let continuation_index = index + 1;
                    self.cells[continuation_index] = Cell {
                        grapheme: String::new(),
                        width: 0,
                        continuation: true,
                        style: self.cells[index].style,
                    };
                } else if previous_width > next_width && base_column + 1 < self.columns {
                    self.cells[index + 1] = Cell::default();
                }
                self.cursor_column = base_column + next_width;
                return;
            }
        }

        let mut width = terminal_grapheme_width(&character.to_string());
        if width == 0 { return; }
        if self.cursor_column >= self.columns {
            if self.auto_wrap {
                self.line_feed();
                self.cursor_column = 0;
            } else {
                self.cursor_column = self.columns.saturating_sub(1);
            }
        }
        if self.cursor_column + width > self.columns {
            if self.auto_wrap {
                self.line_feed();
                self.cursor_column = 0;
            } else {
                // A two-column glyph cannot be represented in the final cell.
                // Use a one-column replacement rather than corrupting the row.
                width = 1;
            }
        }

        let index = self.cursor_row * self.columns + self.cursor_column;
        self.clear_overlapping_grapheme(self.cursor_column, self.cursor_row);
        self.cells[index] = Cell {
            grapheme: character.to_string(),
            width: width as u8,
            continuation: false,
            style: self.style,
        };
        if width == 2 && self.cursor_column + 1 < self.columns {
            self.clear_overlapping_grapheme(self.cursor_column + 1, self.cursor_row);
            self.cells[index + 1] = Cell {
                grapheme: String::new(),
                width: 0,
                continuation: true,
                style: self.style,
            };
        }
        self.cursor_column += width;
        if !self.auto_wrap {
            self.cursor_column = self.cursor_column.min(self.columns.saturating_sub(1));
        }
    }

    fn clear_overlapping_grapheme(&mut self, column: usize, row: usize) {
        if column >= self.columns || row >= self.rows { return; }
        let index = row * self.columns + column;
        if self.cells[index].continuation && column > 0 {
            self.cells[index - 1] = Cell::default();
        } else if self.cells[index].width == 2 && column + 1 < self.columns {
            self.cells[index + 1] = Cell::default();
        }
        self.cells[index] = Cell::default();
    }

    pub fn carriage_return(&mut self) { self.cursor_column = 0; }

    /// Move down one row without changing the horizontal cursor position.
    pub fn line_feed(&mut self) { self.index_down(); }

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
        self.erase_range(start, end);
    }

    pub fn erase_line(&mut self, mode: usize) {
        let start = self.cursor_row * self.columns;
        let cursor = start + self.cursor_column;
        let end = start + self.columns;
        match mode {
            0 => self.erase_range(cursor, end),
            1 => self.erase_range(start, cursor + 1),
            2 => self.erase_range(start, end),
            _ => {}
        }
    }

    pub fn erase_display(&mut self, mode: usize) {
        let cursor = self.cursor_row * self.columns + self.cursor_column;
        match mode {
            0 => self.erase_range(cursor, self.cells.len()),
            1 => self.erase_range(0, cursor + 1),
            2 => self.cells.fill(Cell::default()),
            3 => {
                self.cells.fill(Cell::default());
                self.scrollback.clear();
            }
            _ => {}
        }
    }

    /// Erase a half-open cell range without leaving orphaned wide-glyph cells.
    fn erase_range(&mut self, start: usize, end: usize) {
        let mut first = start.min(self.cells.len());
        let mut last = end.min(self.cells.len());
        if first < last && first % self.columns != 0 && self.cells[first].continuation {
            first -= 1;
        }
        if first < last && last > 0 && last % self.columns != 0 {
            let final_cell = last - 1;
            if self.cells[final_cell].width == 2 && final_cell + 1 < self.cells.len() {
                last += 1;
            }
        }
        self.cells[first..last].fill(Cell::default());
    }

    /// Restore the invariant that every wide base has a continuation and every
    /// continuation belongs to a wide base, including after a narrow resize.
    fn normalize_wide_cells(&mut self) {
        for row in 0..self.rows {
            let start = row * self.columns;
            let end = start + self.columns;
            for index in start..end {
                if self.cells[index].continuation {
                    let valid = index > start && self.cells[index - 1].width == 2
                        && !self.cells[index - 1].continuation;
                    if !valid { self.cells[index] = Cell::default(); }
                } else if self.cells[index].width == 2 {
                    let valid = index + 1 < end && self.cells[index + 1].continuation;
                    if !valid { self.cells[index] = Cell::default(); }
                }
            }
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

    fn index_down(&mut self) {
        if self.cursor_row + 1 < self.rows {
            self.cursor_row += 1;
            return;
        }
        if self.rows == 0 { return; }

        let first = self.cells[..self.columns].to_vec();
        if self.scrollback_limit > 0 {
            self.scrollback.push(first);
            if self.scrollback.len() > self.scrollback_limit {
                self.scrollback.pop_front();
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
        assert_eq!(screen.cell(3, 1).unwrap().grapheme, " ");
    }

    #[test]
    fn erase_display_mode_three_also_clears_scrollback() {
        let mut screen = screen();
        for _ in 0..5 { screen.line_feed(); }
        assert!(screen.scrollback_len() > 0);
        screen.erase_display(3);
        assert_eq!(screen.scrollback_len(), 0);
    }

    #[test]
    fn combining_mark_is_kept_in_previous_grapheme() {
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
    #[test]
    fn overwriting_wide_grapheme_clears_its_continuation() {
        let mut screen = screen();
        screen.put_char('界');
        screen.move_cursor(0, 0);
        screen.put_char('A');
        assert_eq!(screen.cell(0, 0).unwrap().grapheme, "A");
        assert!(!screen.cell(1, 0).unwrap().continuation);
        assert_eq!(screen.cell(1, 0).unwrap().grapheme, " ");
    }

    #[test]
    fn overwriting_continuation_clears_previous_wide_base() {
        let mut screen = screen();
        screen.put_char('界');
        screen.move_cursor(0, 1);
        screen.put_char('B');
        assert_eq!(screen.cell(0, 0).unwrap().grapheme, " ");
        assert_eq!(screen.cell(1, 0).unwrap().grapheme, "B");
        assert!(!screen.cell(1, 0).unwrap().continuation);
    }

    #[test]
    fn emoji_variation_selector_expands_grapheme_to_two_columns() {
        let mut screen = screen();
        screen.put_char('❤');
        assert_eq!(screen.cell(0, 0).unwrap().width, 1);
        screen.put_char('\u{fe0f}');
        assert_eq!(screen.cell(0, 0).unwrap().grapheme, "❤️");
        assert_eq!(screen.cell(0, 0).unwrap().width, 2);
        assert!(screen.cell(1, 0).unwrap().continuation);
        assert_eq!(screen.cursor(), (2, 0));
    }

    #[test]
    fn emoji_zwj_sequence_occupies_two_columns() {
        let mut screen = screen();
        for character in "👩‍💻".chars() {
            screen.put_char(character);
        }
        assert_eq!(screen.cell(0, 0).unwrap().grapheme, "👩‍💻");
        assert_eq!(screen.cell(0, 0).unwrap().width, 2);
        assert!(screen.cell(1, 0).unwrap().continuation);
    }

    #[test]
    fn resize_does_not_leave_orphaned_wide_glyph() {
        let mut screen = screen();
        screen.put_char('界');
        screen.resize(TerminalSize::new(1, 3, 0, 0).unwrap());
        assert_eq!(screen.cell(0, 0).unwrap(), &Cell::default());
    }

    #[test]
    fn erasing_continuation_also_erases_wide_glyph_base() {
        let mut screen = screen();
        screen.put_char('界');
        screen.move_cursor(0, 1);
        screen.erase_line(0);
        assert_eq!(screen.cell(0, 0).unwrap(), &Cell::default());
        assert_eq!(screen.cell(1, 0).unwrap(), &Cell::default());
    }

    #[test]
    fn disabling_autowrap_keeps_cursor_inside_last_column() {
        let mut screen = TerminalScreen::new(TerminalSize::new(3, 2, 0, 0).unwrap(), 4);
        screen.set_auto_wrap(false);
        screen.put_char('a');
        screen.put_char('b');
        screen.put_char('c');
        screen.put_char('d');
        assert_eq!(screen.cursor(), (2, 0));
        assert_eq!(screen.cell(2, 0).unwrap().grapheme, "d");
        assert_eq!(screen.cell(0, 1).unwrap().grapheme, " ");
    }

    #[test]
    fn scrollback_is_bounded_and_exposes_oldest_retained_line() {
        let mut screen = TerminalScreen::new(TerminalSize::new(8, 2, 0, 0).unwrap(), 2);
        screen.put_char('A');
        screen.line_feed();
        screen.put_char('B');
        screen.line_feed();
        screen.put_char('C');
        screen.line_feed();
        screen.put_char('D');
        screen.line_feed();
        assert_eq!(screen.scrollback_len(), 2);
        assert_eq!(screen.scrollback_line(0).unwrap()[0].grapheme, "B");
        assert_eq!(screen.scrollback_line(1).unwrap()[0].grapheme, "C");
    }

}
