// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::{CellStyle, TerminalColor, TerminalScreen};

/// Incremental VT/ANSI parser. It consumes decoded characters and mutates the
/// screen model; it deliberately knows nothing about PTYs or rendering.
#[derive(Clone, Debug)]
enum ParserState {
    Ground,
    Escape,
    Csi(String),
    Osc { escaped: bool },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TerminalModes {
    pub application_cursor_keys: bool,
    pub auto_wrap: bool,
    pub cursor_visible: bool,
    pub bracketed_paste: bool,
}

impl Default for TerminalModes {
    fn default() -> Self {
        Self { application_cursor_keys: false, auto_wrap: true, cursor_visible: true, bracketed_paste: false }
    }
}

#[derive(Clone, Debug)]
pub struct VtEmulator {
    screen: TerminalScreen,
    state: ParserState,
    modes: TerminalModes,
}

impl VtEmulator {
    pub fn new(screen: TerminalScreen) -> Self {
        Self { screen, state: ParserState::Ground, modes: TerminalModes::default() }
    }

    pub fn screen(&self) -> &TerminalScreen { &self.screen }
    pub fn screen_mut(&mut self) -> &mut TerminalScreen { &mut self.screen }
    pub fn modes(&self) -> TerminalModes { self.modes }

    pub fn feed(&mut self, input: &str) {
        for character in input.chars() {
            let state = std::mem::replace(&mut self.state, ParserState::Ground);
            self.state = match state {
                ParserState::Ground => self.ground(character),
                ParserState::Escape => self.escape(character),
                ParserState::Csi(mut parameters) => {
                    if ('\u{40}'..='\u{7e}').contains(&character) {
                        self.execute_csi(&parameters, character);
                        ParserState::Ground
                    } else if ('\u{20}'..='\u{3f}').contains(&character) && parameters.len() < 128 {
                        parameters.push(character);
                        ParserState::Csi(parameters)
                    } else {
                        ParserState::Ground
                    }
                }
                ParserState::Osc { escaped } => {
                    if character == '\u{7}' || (escaped && character == '\\') {
                        ParserState::Ground
                    } else {
                        ParserState::Osc { escaped: character == '\u{1b}' }
                    }
                }
            };
        }
    }

    fn ground(&mut self, character: char) -> ParserState {
        if character == '\u{1b}' { ParserState::Escape } else {
            self.screen.put_char(character);
            ParserState::Ground
        }
    }

    fn escape(&mut self, character: char) -> ParserState {
        match character {
            '[' => ParserState::Csi(String::new()),
            ']' => ParserState::Osc { escaped: false },
            '7' => { self.screen.save_cursor(); ParserState::Ground }
            '8' => { self.screen.restore_cursor(); ParserState::Ground }
            'D' => { self.screen.line_feed(); ParserState::Ground }
            'E' => { self.screen.carriage_return(); self.screen.line_feed(); ParserState::Ground }
            'M' => { self.screen.reverse_index(); ParserState::Ground }
            'c' => { self.screen.reset(); ParserState::Ground }
            _ => ParserState::Ground,
        }
    }

    fn execute_csi(&mut self, raw: &str, final_byte: char) {
        let private = raw.starts_with('?');
        let secondary = raw.starts_with('>');
        let values = raw.trim_start_matches(['?', '>']);
        let params: Vec<usize> = values.split(';')
            .map(|part| if part.is_empty() { 0 } else { part.parse().unwrap_or(0) })
            .collect();
        let first = params.first().copied().unwrap_or(0);
        let one = first.max(1);
        let (row, column) = self.screen.cursor();

        match final_byte {
            'A' if !private => self.screen.move_cursor(row.saturating_sub(one), column),
            'B' if !private => self.screen.move_cursor(row.saturating_add(one), column),
            'C' if !private => self.screen.move_cursor(row, column.saturating_add(one)),
            'D' if !private => self.screen.move_cursor(row, column.saturating_sub(one)),
            'E' if !private => self.screen.move_cursor(row.saturating_add(one), 0),
            'F' if !private => self.screen.move_cursor(row.saturating_sub(one), 0),
            'G' if !private => self.screen.move_cursor(row, first.saturating_sub(1)),
            'H' | 'f' if !private => {
                let target_row = params.first().copied().unwrap_or(1).max(1) - 1;
                let target_col = params.get(1).copied().unwrap_or(1).max(1) - 1;
                self.screen.move_cursor(target_row, target_col);
            }
            'J' if !private => self.screen.erase_display(first),
            'K' if !private => self.screen.erase_line(first),
            'm' if !private => self.apply_sgr(&params),
            's' if !private => self.screen.save_cursor(),
            'u' if !private => self.screen.restore_cursor(),
            'h' | 'l' if private => self.set_private_modes(&params, final_byte == 'h'),
            'h' | 'l' if secondary => {},
            'h' | 'l' => {}
            _ => {}
        }
    }

    fn set_private_modes(&mut self, params: &[usize], enabled: bool) {
        for mode in params {
            match mode {
                1 => self.modes.application_cursor_keys = enabled,
                7 => {
                    self.modes.auto_wrap = enabled;
                    self.screen.set_auto_wrap(enabled);
                },
                25 => self.modes.cursor_visible = enabled,
                2004 => self.modes.bracketed_paste = enabled,
                _ => {}
            }
        }
    }

    fn apply_sgr(&mut self, params: &[usize]) {
        let values = if params.is_empty() { &[0][..] } else { params };
        let mut style = self.screen.style();
        let mut index = 0;
        while index < values.len() {
            match values[index] {
                0 => style = CellStyle::default(),
                1 => style.bold = true,
                3 => style.italic = true,
                4 => style.underline = true,
                7 => style.inverse = true,
                22 => style.bold = false,
                23 => style.italic = false,
                24 => style.underline = false,
                27 => style.inverse = false,
                30..=37 => style.foreground = TerminalColor::Indexed((values[index] - 30) as u8),
                39 => style.foreground = TerminalColor::Default,
                40..=47 => style.background = TerminalColor::Indexed((values[index] - 40) as u8),
                49 => style.background = TerminalColor::Default,
                90..=97 => style.foreground = TerminalColor::Indexed((values[index] - 90 + 8) as u8),
                100..=107 => style.background = TerminalColor::Indexed((values[index] - 100 + 8) as u8),
                38 | 48 if values.get(index + 1) == Some(&5) && values.len() > index + 2 => {
                    let color = TerminalColor::Indexed(values[index + 2].min(255) as u8);
                    if values[index] == 38 { style.foreground = color; } else { style.background = color; }
                    index += 2;
                }
                38 | 48 if values.get(index + 1) == Some(&2) && values.len() > index + 4 => {
                    let color = TerminalColor::Rgb(
                        values[index + 2].min(255) as u8,
                        values[index + 3].min(255) as u8,
                        values[index + 4].min(255) as u8,
                    );
                    if values[index] == 38 { style.foreground = color; } else { style.background = color; }
                    index += 4;
                }
                _ => {}
            }
            index += 1;
        }
        self.screen.set_style(style);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TerminalSize;

    fn emulator() -> VtEmulator {
        VtEmulator::new(TerminalScreen::new(TerminalSize::new(12, 3, 0, 0).unwrap(), 8))
    }

    #[test]
    fn renders_text_and_moves_cursor_with_csi() {
        let mut vt = emulator();
        vt.feed("abc\x1b[2;4HZ");
        assert_eq!(vt.screen().cell(0, 0).unwrap().grapheme, "a");
        assert_eq!(vt.screen().cell(3, 1).unwrap().grapheme, "Z");
    }

    #[test]
    fn applies_sgr_foreground_and_reset() {
        let mut vt = emulator();
        vt.feed("\x1b[31mR\x1b[0mN");
        assert_eq!(vt.screen().cell(0, 0).unwrap().style.foreground, TerminalColor::Indexed(1));
        assert_eq!(vt.screen().cell(1, 0).unwrap().style, CellStyle::default());
    }

    #[test]
    fn clears_screen_and_ignores_osc_metadata() {
        let mut vt = emulator();
        vt.feed("old\x1b]0;title\x07new\x1b[2J");
        assert_eq!(vt.screen().cell(0, 0).unwrap().grapheme, " ");
    }
    #[test]
    fn standard_background_palette_uses_base_indices() {
        let mut vt = emulator();
        vt.feed("\x1b[44mB");
        assert_eq!(vt.screen().cell(0, 0).unwrap().style.background, TerminalColor::Indexed(4));
    }

    #[test]
    fn line_feed_preserves_column_in_vt_stream() {
        let mut vt = emulator();
        vt.feed("\x1b[2;5H\x1bD");
        assert_eq!(vt.screen().cursor(), (4, 2));
    }

    #[test]
    fn erase_display_does_not_home_cursor() {
        let mut vt = emulator();
        vt.feed("\x1b[2;5H\x1b[2J");
        assert_eq!(vt.screen().cursor(), (4, 1));
    }

    #[test]
    fn private_modes_are_set_and_reset_independently() {
        let mut vt = emulator();
        vt.feed("\x1b[?1;25;2004h");
        assert!(vt.modes().application_cursor_keys);
        assert!(vt.modes().cursor_visible);
        assert!(vt.modes().bracketed_paste);
        vt.feed("\x1b[?25l");
        assert!(!vt.modes().cursor_visible);
        assert!(vt.modes().application_cursor_keys);
        assert!(vt.modes().bracketed_paste);
    }

}
