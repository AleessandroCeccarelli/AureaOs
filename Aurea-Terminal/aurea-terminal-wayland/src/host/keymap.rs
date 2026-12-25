// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! xkbcommon keymap and modifier state for the compositor-provided layout.

use std::{fs::File, os::fd::OwnedFd, os::unix::fs::FileExt};

use aurea_terminal_core::KeyModifiers;
use xkbcommon::xkb::{
    self, CONTEXT_NO_FLAGS, Context, KEYMAP_COMPILE_NO_FLAGS, KEYMAP_FORMAT_TEXT_V1, Keycode,
    Keymap, State, keysyms,
};
use xkeysym::Keysym;

/// Evdev codes are offset by 8 in xkb keycodes.
const EVDEV_OFFSET: u32 = 8;
/// A keymap larger than this is not a keymap.
const MAX_KEYMAP_BYTES: usize = 4 * 1024 * 1024;

/// One key press as the view consumes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyEvent {
    pub keysym: Keysym,
    pub utf8: Option<String>,
}

pub struct XkbKeyboard {
    context: Context,
    keymap: Option<Keymap>,
    state: Option<State>,
}

impl XkbKeyboard {
    pub fn new() -> Self {
        Self {
            context: Context::new(CONTEXT_NO_FLAGS),
            keymap: None,
            state: None,
        }
    }

    /// Replace the layout from the compositor's keymap file. Returns `false`
    /// (keeping no layout) when the file cannot be read or compiled.
    pub fn load_from_fd(&mut self, fd: OwnedFd, size: u32) -> bool {
        let size = size as usize;
        self.keymap = None;
        self.state = None;
        if size == 0 || size > MAX_KEYMAP_BYTES {
            return false;
        }
        // Positional read: the descriptor's offset is shared with the sender.
        let file = File::from(fd);
        let mut bytes = vec![0_u8; size];
        if file.read_exact_at(&mut bytes, 0).is_err() {
            return false;
        }
        let end = bytes
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(bytes.len());
        bytes.truncate(end);
        let Ok(text) = String::from_utf8(bytes) else {
            return false;
        };
        self.load_from_text(text)
    }

    pub fn load_from_text(&mut self, text: String) -> bool {
        self.keymap = None;
        self.state = None;
        let Some(keymap) = Keymap::new_from_string(
            &self.context,
            text,
            KEYMAP_FORMAT_TEXT_V1,
            KEYMAP_COMPILE_NO_FLAGS,
        ) else {
            return false;
        };
        self.state = Some(State::new(&keymap));
        self.keymap = Some(keymap);
        true
    }

    /// Translate a raw evdev key into what the view needs.
    pub fn key_event(&self, raw_key: u32) -> Option<KeyEvent> {
        let state = self.state.as_ref()?;
        let code = Keycode::new(raw_key + EVDEV_OFFSET);
        let keysym = state.key_get_one_sym(code);
        if keysym.raw() == keysyms::KEY_NoSymbol {
            return None;
        }
        let text = state.key_get_utf8(code);
        Some(KeyEvent {
            keysym,
            utf8: (!text.is_empty()).then_some(text),
        })
    }

    /// Whether holding this key should auto-repeat.
    pub fn repeats(&self, raw_key: u32) -> bool {
        self.keymap
            .as_ref()
            .is_some_and(|keymap| keymap.key_repeats(Keycode::new(raw_key + EVDEV_OFFSET)))
    }

    pub fn update_modifiers(
        &mut self,
        depressed: u32,
        latched: u32,
        locked: u32,
        group: u32,
    ) -> KeyModifiers {
        let Some(state) = self.state.as_mut() else {
            return KeyModifiers::default();
        };
        state.update_mask(depressed, latched, locked, 0, 0, group);
        let active = |name: &str| state.mod_name_is_active(name, xkb::STATE_MODS_EFFECTIVE);
        KeyModifiers {
            shift: active(xkb::MOD_NAME_SHIFT),
            alt: active(xkb::MOD_NAME_ALT),
            control: active(xkb::MOD_NAME_CTRL),
            super_key: active(xkb::MOD_NAME_LOGO),
        }
    }
}

impl Default for XkbKeyboard {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/host_keymap_tests.rs"]
mod tests;
