// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Text form of [`TerminalPreferences`] for the per-user settings file.
//!
//! One `key=value` per line. Reading is forgiving on purpose: an unknown key
//! (a newer version wrote the file) or an out-of-range value is skipped and
//! the canonical default stays, so a damaged file can never stop the
//! Terminal from starting or hand the runtime an unreasonable budget.

use crate::{TerminalColorScheme, TerminalCursorStyle, TerminalPreferences};

/// Serializes `preferences`.
pub fn render_preferences(preferences: &TerminalPreferences) -> String {
    let style = match preferences.cursor_style() {
        TerminalCursorStyle::Bar => "bar",
        TerminalCursorStyle::Block => "block",
        TerminalCursorStyle::Underline => "underline",
    };
    format!(
        "font_size_tenths={}\nscrollback_lines={}\ncursor_style={style}\ncursor_blink={}\ncopy_on_select={}\nconfirm_close_running_process={}\ncolor_scheme={}\n",
        preferences.font_size_tenths(),
        preferences.scrollback_lines(),
        preferences.cursor_blink(),
        preferences.copy_on_select(),
        preferences.confirm_close_running_process(),
        preferences.color_scheme().key(),
    )
}

/// Reads `content`; anything unusable keeps the default.
pub fn parse_preferences(content: &str) -> TerminalPreferences {
    let mut preferences = TerminalPreferences::default();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        match key {
            "font_size_tenths" => {
                if let Ok(tenths) = value.parse() {
                    preferences.set_font_size_tenths(tenths);
                }
            }
            "scrollback_lines" => {
                if let Ok(lines) = value.parse() {
                    preferences.set_scrollback_lines(lines);
                }
            }
            "cursor_style" => match value {
                "bar" => preferences.set_cursor_style(TerminalCursorStyle::Bar),
                "block" => preferences.set_cursor_style(TerminalCursorStyle::Block),
                "underline" => preferences.set_cursor_style(TerminalCursorStyle::Underline),
                _ => {}
            },
            "cursor_blink" => {
                if let Ok(flag) = value.parse() {
                    preferences.set_cursor_blink(flag);
                }
            }
            "copy_on_select" => {
                if let Ok(flag) = value.parse() {
                    preferences.set_copy_on_select(flag);
                }
            }
            "confirm_close_running_process" => {
                if let Ok(flag) = value.parse() {
                    preferences.set_confirm_close_running_process(flag);
                }
            }
            "color_scheme" => {
                if let Some(scheme) = TerminalColorScheme::from_key(value) {
                    preferences.set_color_scheme(scheme);
                }
            }
            _ => {}
        }
    }
    preferences
}

#[cfg(test)]
#[path = "../tests/unit/preference_file_tests.rs"]
mod tests;
