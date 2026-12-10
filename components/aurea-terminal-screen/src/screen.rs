// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Public screen facade and first-pass VT action interpreter.

use aurea_terminal_vt::VtAction;

use crate::metadata::TerminalMetadata;
use crate::text::cells_to_text;

use crate::{Cell, CellAttributes, Grid, GridError, TerminalColor, UnderlineStyle};

/// Stateful terminal screen with an independently bounded scrollback buffer.
#[derive(Debug, Clone)]
pub struct TerminalScreen {
    grid: Grid,
    inactive_grid: Option<Grid>,
    alternate_active: bool,
    application_cursor: bool,
    bracketed_paste: bool,
    metadata: TerminalMetadata,
}

impl TerminalScreen {
    pub fn new(rows: usize, columns: usize, scrollback_lines: usize) -> Result<Self, GridError> {
        Ok(Self {
            grid: Grid::new(rows, columns, scrollback_lines)?,
            inactive_grid: None,
            alternate_active: false,
            application_cursor: false,
            bracketed_paste: false,
            metadata: TerminalMetadata::default(),
        })
    }

    pub fn rows(&self) -> usize {
        self.grid.rows()
    }
    pub fn columns(&self) -> usize {
        self.grid.columns()
    }
    pub fn cursor(&self) -> crate::Cursor {
        self.grid.cursor
    }
    pub fn cell(&self, row: usize, column: usize) -> Option<&Cell> {
        self.grid.cell(row, column)
    }
    pub fn cells(&self) -> &[Cell] {
        self.grid.cells()
    }
    pub fn scrollback(&self) -> &crate::Scrollback {
        &self.grid.scrollback
    }
    /// Approximate retained history allocation, excluding allocator overhead.
    pub fn scrollback_retained_bytes(&self) -> usize {
        self.grid.scrollback.retained_bytes()
    }
    /// Number of complete rows no longer available because of retention limits.
    pub fn scrollback_evicted_lines(&self) -> u64 {
        self.grid.scrollback.evicted_lines()
    }
    /// Approximate text/cell bytes no longer retained.
    pub fn scrollback_evicted_bytes(&self) -> u64 {
        self.grid.scrollback.evicted_bytes()
    }
    pub fn is_alternate_screen_active(&self) -> bool {
        self.alternate_active
    }
    pub fn application_cursor_mode(&self) -> bool {
        self.application_cursor
    }
    pub fn bracketed_paste_mode(&self) -> bool {
        self.bracketed_paste
    }
    pub fn metadata(&self) -> &TerminalMetadata {
        &self.metadata
    }

    /// Capture an owned, renderer-neutral snapshot for a render pass.
    pub fn render_snapshot(&self) -> crate::TerminalRenderSnapshot {
        crate::TerminalRenderSnapshot::from_screen(self)
    }

    /// Export the visible grid from top to bottom, preserving blank rows.
    pub fn visible_text(&self) -> String {
        self.grid
            .cells()
            .chunks(self.columns())
            .map(cells_to_text)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Export all currently retained scrollback followed by the visible grid.
    ///
    /// The result is complete for the data still retained by this screen.
    /// Lines evicted by the configured scrollback capacity cannot be recovered;
    /// callers should expose that retention boundary in any export UI.
    pub fn export_text(&self) -> String {
        let history = self.grid.scrollback.to_text();
        let visible = self.visible_text();
        if self.grid.scrollback.is_empty() {
            visible
        } else {
            format!("{history}\n{visible}")
        }
    }

    pub fn resize(&mut self, rows: usize, columns: usize) -> Result<(), GridError> {
        self.grid.resize(rows, columns)?;
        if let Some(inactive) = &mut self.inactive_grid {
            inactive.resize(rows, columns)?;
        }
        Ok(())
    }

    /// Discard retained scrollback without altering the visible grid or terminal modes.
    pub fn clear_scrollback(&mut self) {
        self.grid.scrollback.clear();
    }

    pub fn reset(&mut self) {
        if self.alternate_active
            && let Some(inactive) = &mut self.inactive_grid
        {
            std::mem::swap(&mut self.grid, inactive);
        }
        self.alternate_active = false;
        self.application_cursor = false;
        self.bracketed_paste = false;
        self.grid.reset();
        if let Some(inactive) = &mut self.inactive_grid {
            inactive.reset();
        }
        // RIS resets terminal presentation metadata as well as screen modes.
        self.metadata = TerminalMetadata::default();
    }

    /// Apply one parsed protocol action to the terminal screen state.
    pub fn apply(&mut self, action: &VtAction) {
        match action {
            VtAction::Print(character) => self.grid.write_char(*character),
            VtAction::Execute(byte) => self.execute(*byte),
            VtAction::Csi {
                params,
                intermediates,
                ignore,
                action,
            } => {
                if !ignore {
                    self.csi(params, intermediates, *action);
                }
            }
            VtAction::Escape {
                intermediates,
                ignore,
                byte,
            } => {
                if !ignore {
                    self.escape(intermediates, *byte);
                }
            }
            VtAction::Osc { params, .. } => self.metadata.apply_osc(params),
            VtAction::DcsStart { .. } | VtAction::DcsPut(_) | VtAction::DcsEnd => {
                // DCS payloads are deliberately not executed by the screen model.
                // A dedicated, policy-checked feature module may consume them.
            }
        }
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            0x07 => {}
            0x08 => self.grid.backspace(),
            0x09 => {
                let next = ((self.grid.cursor.column / 8) + 1) * 8;
                let row = self.grid.cursor.row;
                self.grid.move_cursor(row, next.min(self.columns() - 1));
            }
            0x0A..=0x0C => self.grid.line_feed(),
            0x0D => self.grid.carriage_return(),
            _ => {}
        }
    }

    fn escape(&mut self, intermediates: &[u8], byte: u8) {
        if !intermediates.is_empty() {
            return;
        }
        match byte {
            b'7' => self.grid.save_cursor(),
            b'8' => self.grid.restore_cursor(),
            b'D' => self.grid.line_feed(),
            b'E' => {
                self.grid.line_feed();
                self.grid.carriage_return();
            }
            b'M' => self.grid.reverse_index(),
            b'c' => self.grid.reset(),
            _ => {}
        }
    }

    fn csi(&mut self, params: &[Vec<u16>], intermediates: &[u8], action: char) {
        let values: Vec<u16> = params
            .iter()
            .map(|group| group.first().copied().unwrap_or(0))
            .collect();
        if intermediates.len() == 1 && intermediates[0] == b'?' {
            if action == 'h' || action == 'l' {
                self.private_modes(&values, action == 'h');
            }
            return;
        }
        if !intermediates.is_empty() {
            return;
        }
        let first = values.first().copied().unwrap_or(0);
        let count = usize::from(if first == 0 { 1 } else { first }).min(1000);
        match action {
            'A' => self.grid.move_relative(-(count as isize), 0),
            'B' => self.grid.move_relative(count as isize, 0),
            'C' => self.grid.move_relative(0, count as isize),
            'D' => self.grid.move_relative(0, -(count as isize)),
            'E' => {
                self.grid.move_relative(count as isize, 0);
                self.grid.carriage_return();
            }
            'F' => {
                self.grid.move_relative(-(count as isize), 0);
                self.grid.carriage_return();
            }
            'G' | '`' => {
                let row = self.grid.cursor.row;
                self.grid
                    .move_cursor(row, usize::from(first.saturating_sub(1)));
            }
            'd' => self.grid.move_cursor(
                usize::from(first.saturating_sub(1)),
                self.grid.cursor.column,
            ),
            'H' | 'f' => {
                let row = usize::from(values.first().copied().unwrap_or(1).max(1) - 1);
                let column = usize::from(values.get(1).copied().unwrap_or(1).max(1) - 1);
                self.grid.move_cursor(row, column);
            }
            'J' => self.grid.erase_display(first),
            'K' => self.grid.erase_line(first),
            'm' => {
                let sgr_values: Vec<u16> = params
                    .iter()
                    .flat_map(|group| group.iter().copied())
                    .collect();
                self.sgr(&sgr_values);
            }
            'r' => {
                let top = usize::from(values.first().copied().unwrap_or(1).max(1) - 1);
                let bottom =
                    usize::from(values.get(1).copied().unwrap_or(self.rows() as u16).max(1) - 1);
                self.grid.set_scroll_region(top, bottom);
            }
            's' => self.grid.save_cursor(),
            'u' => self.grid.restore_cursor(),
            _ => {}
        }
    }

    fn switch_alternate(&mut self, enabled: bool, clear: bool, save_primary_cursor: bool) {
        if enabled == self.alternate_active {
            return;
        }
        if enabled {
            if save_primary_cursor {
                self.grid.save_cursor();
            }
            if self.inactive_grid.is_none() {
                let rows = self.grid.rows();
                let columns = self.grid.columns();
                self.inactive_grid = Grid::new(rows, columns, 0).ok();
            }
            if let Some(inactive) = &mut self.inactive_grid {
                if clear {
                    inactive.reset();
                }
                std::mem::swap(&mut self.grid, inactive);
                self.alternate_active = true;
            }
        } else if let Some(inactive) = &mut self.inactive_grid {
            std::mem::swap(&mut self.grid, inactive);
            self.alternate_active = false;
            if save_primary_cursor {
                self.grid.restore_cursor();
            }
            if clear {
                inactive.reset();
            }
        }
    }

    fn private_modes(&mut self, values: &[u16], enabled: bool) {
        for mode in values {
            match mode {
                1 => self.application_cursor = enabled,
                6 => self.grid.set_origin_mode(enabled),
                7 => self.grid.set_wraparound(enabled),
                25 => self.grid.set_cursor_visible(enabled),
                2004 => self.bracketed_paste = enabled,
                47 => self.switch_alternate(enabled, false, false),
                1047 => self.switch_alternate(enabled, true, false),
                1049 => self.switch_alternate(enabled, true, true),
                _ => {}
            }
        }
    }

    fn sgr(&mut self, values: &[u16]) {
        if values.is_empty() {
            self.grid.attributes = CellAttributes::default();
            return;
        }
        let mut index = 0;
        while index < values.len() {
            match values[index] {
                0 => self.grid.attributes = CellAttributes::default(),
                1 => self.grid.attributes.bold = true,
                2 => self.grid.attributes.faint = true,
                3 => self.grid.attributes.italic = true,
                4 => self.grid.attributes.underline = UnderlineStyle::Single,
                7 => self.grid.attributes.inverse = true,
                8 => self.grid.attributes.hidden = true,
                9 => self.grid.attributes.strike = true,
                21 => self.grid.attributes.underline = UnderlineStyle::Double,
                22 => {
                    self.grid.attributes.bold = false;
                    self.grid.attributes.faint = false;
                }
                23 => self.grid.attributes.italic = false,
                24 => self.grid.attributes.underline = UnderlineStyle::None,
                27 => self.grid.attributes.inverse = false,
                28 => self.grid.attributes.hidden = false,
                29 => self.grid.attributes.strike = false,
                30..=37 => {
                    self.grid.attributes.foreground =
                        TerminalColor::Indexed((values[index] - 30) as u8)
                }
                39 => self.grid.attributes.foreground = TerminalColor::Default,
                40..=47 => {
                    self.grid.attributes.background =
                        TerminalColor::Indexed((values[index] - 40) as u8)
                }
                49 => self.grid.attributes.background = TerminalColor::Default,
                90..=97 => {
                    self.grid.attributes.foreground =
                        TerminalColor::Indexed((values[index] - 90 + 8) as u8)
                }
                100..=107 => {
                    self.grid.attributes.background =
                        TerminalColor::Indexed((values[index] - 100 + 8) as u8)
                }
                38 | 48 if values.get(index + 1) == Some(&5) && values.len() > index + 2 => {
                    let color = TerminalColor::Indexed(values[index + 2].min(255) as u8);
                    if values[index] == 38 {
                        self.grid.attributes.foreground = color;
                    } else {
                        self.grid.attributes.background = color;
                    }
                    index += 2;
                }
                38 | 48 if values.get(index + 1) == Some(&2) && values.len() > index + 4 => {
                    let color = TerminalColor::Rgb {
                        red: values[index + 2].min(255) as u8,
                        green: values[index + 3].min(255) as u8,
                        blue: values[index + 4].min(255) as u8,
                    };
                    if values[index] == 38 {
                        self.grid.attributes.foreground = color;
                    } else {
                        self.grid.attributes.background = color;
                    }
                    index += 4;
                }
                _ => {}
            }
            index += 1;
        }
    }
}

#[cfg(test)]
mod export_tests {
    use super::*;
    use aurea_terminal_vt::VtAction;

    fn print(screen: &mut TerminalScreen, text: &str) {
        for character in text.chars() {
            if character == '\n' {
                screen.apply(&VtAction::Execute(0x0A));
                screen.apply(&VtAction::Execute(0x0D));
            } else {
                screen.apply(&VtAction::Print(character));
            }
        }
    }

    #[test]
    fn terminal_reset_clears_osc_metadata() {
        let mut screen = TerminalScreen::new(2, 12, 4).unwrap();
        screen.apply(&VtAction::Osc {
            params: vec![b"2".to_vec(), b"Aurea Terminal".to_vec()],
            bell_terminated: true,
        });
        assert_eq!(screen.metadata().title(), Some("Aurea Terminal"));

        screen.reset();

        assert_eq!(screen.metadata().title(), None);
        assert_eq!(screen.metadata().icon_name(), None);
        assert_eq!(screen.metadata().working_directory(), None);
        assert_eq!(screen.metadata().active_hyperlink(), None);
    }

    #[test]
    fn exports_scrollback_before_visible_rows() {
        let mut screen = TerminalScreen::new(2, 8, 4).unwrap();
        print(&mut screen, "one\ntwo\nthree");
        assert_eq!(screen.export_text(), "one\ntwo\nthree");
    }

    #[test]
    fn visible_export_preserves_empty_rows_and_trims_padding() {
        let mut screen = TerminalScreen::new(3, 8, 0).unwrap();
        print(&mut screen, "hello");
        assert_eq!(screen.visible_text(), "hello\n\n");
    }

    #[test]
    fn export_keeps_wide_graphemes_once() {
        let mut screen = TerminalScreen::new(1, 8, 0).unwrap();
        print(&mut screen, "界");
        assert_eq!(screen.visible_text(), "界");
    }

    #[test]
    fn export_reports_only_retained_scrollback_content() {
        let mut screen = TerminalScreen::new(1, 8, 1).unwrap();
        print(&mut screen, "one\ntwo\nthree");
        assert_eq!(screen.export_text(), "two\nthree");
    }
}
