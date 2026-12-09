// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::{SystemSummary, TerminalModes, TerminalScreen, TerminalSize, Utf8Decoder, VtEmulator};

/// Stateful bridge from arbitrary PTY byte chunks to the terminal screen model.
///
/// UTF-8 decoding and VT parsing are deliberately composed here, outside the
/// PTY worker and outside the graphical event loop. Chunk boundaries may split
/// both UTF-8 code points and terminal escape sequences.
pub struct TerminalEngine {
    decoder: Utf8Decoder,
    emulator: VtEmulator,
    welcome_shown: bool,
}

impl TerminalEngine {
    pub fn new(size: TerminalSize, scrollback_limit: usize) -> Self {
        let screen = TerminalScreen::new(size, scrollback_limit);
        Self {
            decoder: Utf8Decoder::new(),
            emulator: VtEmulator::new(screen),
            welcome_shown: false,
        }
    }

    /// Consume one PTY output chunk. The decoder retains incomplete UTF-8
    /// sequences and the VT parser retains incomplete control sequences.
    pub fn feed_output(&mut self, bytes: &[u8]) {
        let characters = self.decoder.push(bytes);
        if !characters.is_empty() {
            let text: String = characters.into_iter().collect();
            self.emulator.feed(&text);
        }
    }

    /// Flush a truncated UTF-8 tail when the PTY reaches EOF.
    pub fn finish_output(&mut self) {
        let trailing: String = self.decoder.finish().into_iter().collect();
        if !trailing.is_empty() {
            self.emulator.feed(&trailing);
        }
    }

    /// Draw the AureaOS greeting once, before the shell's first output.
    /// The application may omit this call when the user disables the greeting.
    pub fn show_welcome(&mut self) -> bool {
        if self.welcome_shown {
            return false;
        }
        self.welcome_shown = true;
        self.emulator.feed(&SystemSummary::collect().render());
        true
    }

    pub fn resize(&mut self, size: TerminalSize) {
        self.emulator.screen_mut().resize(size);
    }

    pub fn screen(&self) -> &TerminalScreen {
        self.emulator.screen()
    }

    pub fn modes(&self) -> TerminalModes {
        self.emulator.modes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> TerminalEngine {
        TerminalEngine::new(TerminalSize::new(12, 3, 0, 0).unwrap(), 8)
    }

    #[test]
    fn welcome_is_shown_only_once_when_requested() {
        let mut engine = engine();
        assert!(engine.show_welcome());
        assert!(!engine.show_welcome());
        assert!(engine.screen().cell(0, 0).is_some());
    }

    #[test]
    fn joins_utf8_split_across_pty_chunks() {
        let mut engine = engine();
        engine.feed_output(&[0xF0, 0x9F]);
        engine.feed_output(&[0x98, 0x80]);
        assert_eq!(engine.screen().cell(0, 0).unwrap().grapheme, "😀");
    }

    #[test]
    fn joins_vt_control_sequence_split_across_chunks() {
        let mut engine = engine();
        engine.feed_output(b"before\x1b[");
        engine.feed_output(b"2;3Hafter");
        assert_eq!(engine.screen().cell(0, 0).unwrap().grapheme, "b");
        assert_eq!(engine.screen().cell(2, 1).unwrap().grapheme, "a");
    }

    #[test]
    fn flushes_incomplete_utf8_as_replacement_character() {
        let mut engine = engine();
        engine.feed_output(&[0xE2, 0x82]);
        engine.finish_output();
        assert_eq!(engine.screen().cell(0, 0).unwrap().grapheme, "�");
    }
}
