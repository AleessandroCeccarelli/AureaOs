// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal dropdown menus
// Copyright (C) 2026 Alessandro Ceccarelli

//! Human readable shortcut hints such as "Ctrl+Shift+T".

use aurea_terminal_core::KeyCode;
use aurea_terminal_runtime::TerminalKeyChord;

pub fn chord_text(chord: &TerminalKeyChord) -> String {
    let mut parts: Vec<String> = Vec::new();
    if chord.modifiers.control {
        parts.push("Ctrl".into());
    }
    if chord.modifiers.alt {
        parts.push("Alt".into());
    }
    if chord.modifiers.shift {
        parts.push("Shift".into());
    }
    parts.push(match &chord.key {
        KeyCode::Character(text) => text.to_uppercase(),
        KeyCode::Function(number) => format!("F{number}"),
        KeyCode::Tab | KeyCode::BackTab => "Tab".into(),
        KeyCode::Enter => "Enter".into(),
        KeyCode::Escape => "Esc".into(),
        other => format!("{other:?}"),
    });
    parts.join("+")
}

#[cfg(test)]
#[path = "../../tests/unit/dropdown_shortcut_text_tests.rs"]
mod tests;
