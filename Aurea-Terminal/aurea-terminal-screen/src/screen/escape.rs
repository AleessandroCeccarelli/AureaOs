// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Two-byte `ESC` sequences without parameters.

use super::TerminalScreen;

impl TerminalScreen {
    pub(super) fn escape(&mut self, intermediates: &[u8], byte: u8) {
        if !intermediates.is_empty() {
            // Character-set designation and similar sequences are not modelled.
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
            b'H' => self.tab_stops.set(self.grid.cursor.column),
            b'M' => self.grid.reverse_index(),
            b'=' => self.modes.application_keypad = true,
            b'>' => self.modes.application_keypad = false,
            b'c' => self.reset(),
            _ => {}
        }
    }
}
