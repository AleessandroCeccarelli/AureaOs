// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! C0 control characters.

use super::TerminalScreen;

impl TerminalScreen {
    pub(super) fn execute(&mut self, byte: u8) {
        match byte {
            // BEL is a frontend concern; the screen model has no audio or flash.
            0x07 => {}
            0x08 => self.grid.backspace(),
            0x09 => {
                let target = self.tab_stops.forward(self.grid.cursor.column, 1);
                self.grid.set_column(target);
            }
            0x0A..=0x0C => {
                self.grid.line_feed();
                if self.modes.newline {
                    self.grid.carriage_return();
                }
            }
            0x0D => self.grid.carriage_return(),
            _ => {}
        }
    }
}
