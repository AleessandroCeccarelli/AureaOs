// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal input adapters
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keysym to terminal key translation.

use aurea_terminal_core::{KeyCode, KeyModifiers};
use smithay_client_toolkit::seat::keyboard::Keysym;

/// What a key press means for the terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyInput {
    /// A logical key, to be matched against shortcuts and then encoded for the PTY.
    Key {
        code: KeyCode,
        modifiers: KeyModifiers,
    },
    /// Text already composed by xkb (dead keys, Compose, AltGr). Sent verbatim.
    Text(String),
    /// Modifier-only or unmapped press.
    Ignore,
}

fn named_key(keysym: Keysym) -> Option<KeyCode> {
    let raw = keysym.raw();
    let function_first = Keysym::F1.raw();
    if (function_first..=function_first + 11).contains(&raw) {
        return Some(KeyCode::Function((raw - function_first + 1) as u8));
    }
    Some(match keysym {
        Keysym::Return | Keysym::KP_Enter => KeyCode::Enter,
        Keysym::Tab | Keysym::KP_Tab => KeyCode::Tab,
        Keysym::ISO_Left_Tab => KeyCode::BackTab,
        Keysym::BackSpace => KeyCode::Backspace,
        Keysym::Escape => KeyCode::Escape,
        Keysym::Up | Keysym::KP_Up => KeyCode::Up,
        Keysym::Down | Keysym::KP_Down => KeyCode::Down,
        Keysym::Left | Keysym::KP_Left => KeyCode::Left,
        Keysym::Right | Keysym::KP_Right => KeyCode::Right,
        Keysym::Home | Keysym::KP_Home => KeyCode::Home,
        Keysym::End | Keysym::KP_End => KeyCode::End,
        Keysym::Insert | Keysym::KP_Insert => KeyCode::Insert,
        Keysym::Delete | Keysym::KP_Delete => KeyCode::Delete,
        Keysym::Page_Up | Keysym::KP_Page_Up => KeyCode::PageUp,
        Keysym::Page_Down | Keysym::KP_Page_Down => KeyCode::PageDown,
        _ => return None,
    })
}

fn is_modifier_only(keysym: Keysym) -> bool {
    matches!(
        keysym,
        Keysym::Shift_L
            | Keysym::Shift_R
            | Keysym::Control_L
            | Keysym::Control_R
            | Keysym::Alt_L
            | Keysym::Alt_R
            | Keysym::Meta_L
            | Keysym::Meta_R
            | Keysym::Super_L
            | Keysym::Super_R
            | Keysym::Hyper_L
            | Keysym::Hyper_R
            | Keysym::Caps_Lock
            | Keysym::Num_Lock
            | Keysym::Scroll_Lock
            | Keysym::ISO_Level3_Shift
            | Keysym::ISO_Level5_Shift
            | Keysym::Mode_switch
    )
}

/// Translate one key press.
///
/// `utf8` is the text xkb produced for the press, already composed by the
/// layout. It is preferred whenever Control and Alt are not held, so Italian
/// accents, AltGr symbols and dead keys arrive exactly as typed.
pub fn translate_key(keysym: Keysym, utf8: Option<&str>, modifiers: KeyModifiers) -> KeyInput {
    if is_modifier_only(keysym) {
        return KeyInput::Ignore;
    }
    if let Some(code) = named_key(keysym) {
        return KeyInput::Key { code, modifiers };
    }
    if modifiers.control || modifiers.alt || modifiers.super_key {
        // Chords use the layout's base character, not the control code xkb
        // produced, so shortcuts and `encode_key` see the letter itself.
        let base = keysym.key_char().filter(|ch| !ch.is_control());
        return match base {
            Some(ch) => KeyInput::Key {
                code: KeyCode::Character(ch.to_string()),
                modifiers,
            },
            None => KeyInput::Ignore,
        };
    }
    match utf8 {
        Some(text) if !text.is_empty() && !text.chars().all(char::is_control) => {
            KeyInput::Text(text.to_owned())
        }
        _ => KeyInput::Ignore,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/input_keymap_tests.rs"]
mod tests;
