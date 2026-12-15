// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! SM/RM and DECSET/DECRST dispatch.

use super::TerminalScreen;

impl TerminalScreen {
    /// `CSI ? Pm h` / `CSI ? Pm l`.
    pub(super) fn private_modes(&mut self, values: &[u16], enabled: bool) {
        for &mode in values {
            if self.modes.set_private(mode, enabled) {
                continue;
            }
            match mode {
                6 => self.grid.set_origin_mode(enabled),
                7 => self.grid.set_wraparound(enabled),
                25 => self.grid.set_cursor_visible(enabled),
                47 => self.switch_alternate(enabled, false, false),
                1047 => self.switch_alternate(enabled, true, false),
                1049 => self.switch_alternate(enabled, true, true),
                _ => {}
            }
        }
    }

    /// `CSI Pm h` / `CSI Pm l`.
    pub(super) fn ansi_modes(&mut self, values: &[u16], enabled: bool) {
        for &mode in values {
            self.modes.set_ansi(mode, enabled);
        }
    }
}
