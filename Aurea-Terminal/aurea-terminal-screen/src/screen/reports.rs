// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Replies to device attribute, status and size queries.
//!
//! Only reports that reveal nothing beyond terminal geometry and cursor state
//! are answered. Title and icon-label reports are deliberately absent because
//! they are a known way to inject text into the shell's input.

use super::TerminalScreen;

/// Primary device attributes: VT220 level with ANSI color.
const PRIMARY_DEVICE_ATTRIBUTES: &[u8] = b"\x1b[?62;22c";
/// Secondary device attributes: terminal type 1, version 10, no ROM cartridge.
const SECONDARY_DEVICE_ATTRIBUTES: &[u8] = b"\x1b[>1;10;0c";

impl TerminalScreen {
    /// `CSI c` and `CSI > c`.
    pub(super) fn report_device_attributes(&mut self, secondary: bool) {
        self.replies.push(if secondary {
            SECONDARY_DEVICE_ATTRIBUTES
        } else {
            PRIMARY_DEVICE_ATTRIBUTES
        });
    }

    /// `CSI 5 n` (operating status) and `CSI 6 n` (cursor position).
    pub(super) fn report_status(&mut self, request: u16) {
        match request {
            5 => self.replies.push(b"\x1b[0n"),
            6 => {
                let cursor = self.grid.cursor;
                let row = cursor.row + 1 - self.grid.origin_top();
                let reply = format!("\x1b[{};{}R", row, cursor.column + 1);
                self.replies.push(reply.as_bytes());
            }
            _ => {}
        }
    }

    /// `CSI 18 t`: text area size in characters.
    pub(super) fn report_text_area_size(&mut self) {
        let reply = format!("\x1b[8;{};{}t", self.rows(), self.columns());
        self.replies.push(reply.as_bytes());
    }
}
