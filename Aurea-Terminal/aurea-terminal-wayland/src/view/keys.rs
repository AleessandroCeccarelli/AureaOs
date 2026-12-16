// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard events: shortcuts first, then the PTY.

use aurea_terminal_core::KeyModifiers;
use smithay_client_toolkit::seat::keyboard::Keysym;

use super::{HostRequest, TerminalView};
use crate::input::{KeyInput, translate_key};

impl TerminalView {
    /// Track the modifier state reported by the compositor.
    pub fn set_modifiers(&mut self, modifiers: KeyModifiers) {
        self.modifiers = modifiers;
    }

    /// Handle one key press or repeat.
    pub fn key_pressed(&mut self, keysym: Keysym, utf8: Option<&str>) -> HostRequest {
        let modifiers = self.modifiers;
        match translate_key(keysym, utf8, modifiers) {
            KeyInput::Ignore => HostRequest::None,
            KeyInput::Text(text) => {
                self.snap_to_bottom();
                if let Err(error) = self.app.send_text(&text) {
                    self.status = Some(format!("{error}"));
                }
                HostRequest::None
            }
            KeyInput::Key { code, modifiers } => {
                match self.app.resolve_shortcut(&code, modifiers) {
                    Ok(Some(effect)) => {
                        self.dirty = true;
                        return self.handle_effect(effect);
                    }
                    Ok(None) => {}
                    Err(error) => {
                        self.status = Some(format!("{error}"));
                        return HostRequest::None;
                    }
                }
                self.snap_to_bottom();
                if let Err(error) = self.app.send_key(&code, modifiers) {
                    self.status = Some(format!("{error}"));
                }
                HostRequest::None
            }
        }
    }

    /// Typing returns the view to live output.
    fn snap_to_bottom(&mut self) {
        let Some(id) = self.app.active_session_id() else {
            return;
        };
        let Some(total) = self.app.active_total_rows() else {
            return;
        };
        if self
            .app
            .viewport(id)
            .is_some_and(|viewport| !viewport.is_following_output())
        {
            self.app
                .scroll_viewport(id, isize::MAX / 2, total, usize::from(self.rows));
            self.dirty = true;
        }
    }
}
