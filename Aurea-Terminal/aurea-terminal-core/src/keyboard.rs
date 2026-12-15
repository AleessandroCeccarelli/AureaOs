// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-independent xterm keyboard and bracketed-paste encoding.
//!
//! The Wayland frontend supplies composed text from the active input method.
//! This module encodes terminal key actions and does not replace keyboard layout
//! or compose-engine handling.

/// Modifier state using xterm bit assignments.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyModifiers {
    pub shift: bool,
    pub alt: bool,
    pub control: bool,
    pub super_key: bool,
}

impl KeyModifiers {
    fn xterm_parameter(self) -> u8 {
        1 + u8::from(self.shift) + 2 * u8::from(self.alt) + 4 * u8::from(self.control)
    }
}

/// Logical terminal key, independent from physical keyboard scancodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyCode {
    Character(String),
    Enter,
    Tab,
    Backspace,
    Escape,
    BackTab,
    Up,
    Down,
    Right,
    Left,
    Home,
    End,
    Insert,
    Delete,
    PageUp,
    PageDown,
    Function(u8),
}

/// Modes negotiated by DEC private modes and terminal capability handling.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyboardMode {
    pub application_cursor: bool,
    pub bracketed_paste: bool,
}

impl KeyboardMode {
    pub const fn new() -> Self {
        Self {
            application_cursor: false,
            bracketed_paste: false,
        }
    }
}

/// Encode one logical key into bytes suitable for the terminal PTY input queue.
pub fn encode_key(key: &KeyCode, modifiers: KeyModifiers, mode: KeyboardMode) -> Vec<u8> {
    // Super is reserved for compositor-level shortcuts and must never leak
    // into the shell input stream, even if a frontend forwards the event.
    if modifiers.super_key {
        return Vec::new();
    }

    let modifier = modifiers.xterm_parameter();
    let mut output = match key {
        KeyCode::Character(text) => {
            if modifiers.control {
                control_character(text).unwrap_or_else(|| text.as_bytes().to_vec())
            } else {
                text.as_bytes().to_vec()
            }
        }
        KeyCode::Enter => b"\r".to_vec(),
        KeyCode::Tab if modifiers.shift => b"\x1b[Z".to_vec(),
        KeyCode::Tab => b"\t".to_vec(),
        KeyCode::BackTab => b"\x1b[Z".to_vec(),
        KeyCode::Backspace => b"\x7f".to_vec(),
        KeyCode::Escape => b"\x1b".to_vec(),
        KeyCode::Up => cursor_key(b'A', mode.application_cursor, modifier),
        KeyCode::Down => cursor_key(b'B', mode.application_cursor, modifier),
        KeyCode::Right => cursor_key(b'C', mode.application_cursor, modifier),
        KeyCode::Left => cursor_key(b'D', mode.application_cursor, modifier),
        KeyCode::Home => cursor_key(b'H', mode.application_cursor, modifier),
        KeyCode::End => cursor_key(b'F', mode.application_cursor, modifier),
        KeyCode::Insert => tilde_key(2, modifier),
        KeyCode::Delete => tilde_key(3, modifier),
        KeyCode::PageUp => tilde_key(5, modifier),
        KeyCode::PageDown => tilde_key(6, modifier),
        KeyCode::Function(number) => function_key(*number, modifier),
    };
    if modifiers.alt && matches!(key, KeyCode::Character(_)) {
        output.insert(0, 0x1b);
    }
    output
}

/// Wrap pasted text when DEC bracketed-paste mode is active.
pub fn encode_paste(text: &str, mode: KeyboardMode) -> Vec<u8> {
    let mut output = Vec::with_capacity(text.len() + if mode.bracketed_paste { 12 } else { 0 });
    if mode.bracketed_paste {
        output.extend_from_slice(b"\x1b[200~");
    }
    output.extend_from_slice(text.as_bytes());
    if mode.bracketed_paste {
        output.extend_from_slice(b"\x1b[201~");
    }
    output
}

fn cursor_key(final_byte: u8, application: bool, modifier: u8) -> Vec<u8> {
    if modifier != 1 {
        format!("\x1b[1;{}{}", modifier, final_byte as char).into_bytes()
    } else if application {
        vec![0x1b, b'O', final_byte]
    } else {
        vec![0x1b, b'[', final_byte]
    }
}

fn tilde_key(number: u8, modifier: u8) -> Vec<u8> {
    if modifier == 1 {
        format!("\x1b[{}~", number).into_bytes()
    } else {
        format!("\x1b[{};{}~", number, modifier).into_bytes()
    }
}

fn function_key(number: u8, modifier: u8) -> Vec<u8> {
    let (final_byte, tilde) = match number {
        1 => (Some(b'P'), None),
        2 => (Some(b'Q'), None),
        3 => (Some(b'R'), None),
        4 => (Some(b'S'), None),
        5 => (None, Some(15)),
        6 => (None, Some(17)),
        7 => (None, Some(18)),
        8 => (None, Some(19)),
        9 => (None, Some(20)),
        10 => (None, Some(21)),
        11 => (None, Some(23)),
        12 => (None, Some(24)),
        _ => return Vec::new(),
    };
    if let Some(number) = tilde {
        tilde_key(number, modifier)
    } else if modifier == 1 {
        vec![0x1b, b'O', final_byte.unwrap()]
    } else {
        format!("\x1b[1;{}{}", modifier, final_byte.unwrap() as char).into_bytes()
    }
}

fn control_character(text: &str) -> Option<Vec<u8>> {
    let mut chars = text.chars();
    let character = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    let byte = match character {
        '@'..='_' => (character as u8) & 0x1f,
        'a'..='z' => character as u8 - b'a' + 1,
        ' ' => 0,
        '?' => 0x7f,
        _ => return None,
    };
    Some(vec![byte])
}

#[cfg(test)]
#[path = "../tests/unit/keyboard_tests.rs"]
mod tests;
