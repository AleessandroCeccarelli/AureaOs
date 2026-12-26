// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard events: shortcuts first, then the PTY.

use aurea_terminal_core::{KeyCode, KeyModifiers};
use xkeysym::Keysym;

use super::overlay_input::{is_palette_chord, is_preferences_chord, overlay_key};
use super::prompt_jump::prompt_jump_chord;
use super::{HostRequest, TerminalView};
use crate::input::{KeyInput, translate_key};
use crate::overlay::OverlayKey;

impl TerminalView {
    /// Track the modifier state reported by the compositor.
    pub fn set_modifiers(&mut self, modifiers: KeyModifiers) {
        self.modifiers = modifiers;
        self.refresh_link_hover();
    }

    /// Handle one key press or repeat.
    pub fn key_pressed(&mut self, keysym: Keysym, utf8: Option<&str>) -> HostRequest {
        self.restart_cursor_blink();
        let modifiers = self.modifiers;
        let input = translate_key(keysym, utf8, modifiers);
        if self.dropdown.is_some() {
            self.close_dropdown();
            if matches!(
                &input,
                KeyInput::Key {
                    code: KeyCode::Escape,
                    ..
                }
            ) {
                return HostRequest::None;
            }
        }
        if self.overlay_open() {
            let key = match &input {
                KeyInput::Text(text) => Some(OverlayKey::Text(text.clone())),
                KeyInput::Key { code, modifiers } => overlay_key(code, *modifiers),
                KeyInput::Ignore => None,
            };
            return key.map_or(HostRequest::None, |key| self.overlay_key_pressed(key));
        }
        if let KeyInput::Key { code, modifiers } = &input
            && is_palette_chord(code, *modifiers)
        {
            self.open_palette();
            return HostRequest::None;
        }
        if let KeyInput::Key { code, modifiers } = &input
            && let Some(forward) = prompt_jump_chord(code, *modifiers)
        {
            self.jump_prompt(forward);
            return HostRequest::None;
        }
        if let KeyInput::Key {
            code: KeyCode::Function(3),
            modifiers,
        } = &input
            && !modifiers.control
            && !modifiers.alt
        {
            self.find_step(!modifiers.shift);
            return HostRequest::None;
        }
        if let KeyInput::Key { code, modifiers } = &input
            && is_preferences_chord(code, *modifiers)
        {
            self.open_preferences();
            return HostRequest::None;
        }
        if let KeyInput::Key { code, modifiers } = &input
            && self.copy_with_chord(code, *modifiers)
        {
            return HostRequest::None;
        }
        self.track_password(&input);
        match input {
            KeyInput::Ignore => HostRequest::None,
            KeyInput::Text(_) if self.read_only => HostRequest::None,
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
                if self.read_only {
                    return HostRequest::None;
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
    pub(super) fn snap_to_bottom(&mut self) {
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
