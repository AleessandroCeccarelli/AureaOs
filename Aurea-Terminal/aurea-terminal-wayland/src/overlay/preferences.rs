// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal overlays
// Copyright (C) 2026 Alessandro Ceccarelli

//! Preferences panel: which rows exist, how a key changes them and how the
//! current value reads. The panel never stores settings; it edits the shared
//! [`TerminalPreferences`] and shows a refreshed copy of the lines.

use crate::labels::text;
use aurea_human_interfaces::localization::TerminalText as T;
use aurea_terminal_runtime::{TerminalCursorStyle, TerminalPreferences};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreferenceRow {
    FontSize,
    CursorStyle,
    CursorBlink,
    CopyOnSelect,
    ConfirmClose,
    ColorScheme,
}

pub const PREFERENCE_ROWS: [PreferenceRow; 6] = [
    PreferenceRow::FontSize,
    PreferenceRow::CursorStyle,
    PreferenceRow::CursorBlink,
    PreferenceRow::CopyOnSelect,
    PreferenceRow::ConfirmClose,
    PreferenceRow::ColorScheme,
];

impl PreferenceRow {
    pub fn label(self) -> &'static str {
        match self {
            Self::FontSize => text(T::FontSize),
            Self::CursorStyle => text(T::CursorStyle),
            Self::CursorBlink => text(T::CursorBlink),
            Self::CopyOnSelect => text(T::CopyOnSelect),
            Self::ConfirmClose => text(T::ConfirmClose),
            Self::ColorScheme => text(T::ColorScheme),
        }
    }

    /// Current value as the panel shows it.
    pub fn value(self, preferences: &TerminalPreferences) -> String {
        let on_off = |value: bool| if value { text(T::On) } else { text(T::Off) }.to_owned();
        match self {
            Self::FontSize => format!("{:.1} pt", preferences.font_size_points()),
            Self::CursorStyle => match preferences.cursor_style() {
                TerminalCursorStyle::Bar => text(T::CursorBar),
                TerminalCursorStyle::Block => text(T::CursorBlock),
                TerminalCursorStyle::Underline => text(T::CursorUnderline),
            }
            .to_owned(),
            Self::CursorBlink => on_off(preferences.cursor_blink()),
            Self::CopyOnSelect => on_off(preferences.copy_on_select()),
            Self::ConfirmClose => on_off(preferences.confirm_close_running_process()),
            Self::ColorScheme => preferences.color_scheme().display_name().to_owned(),
        }
    }

    /// Change the value one step. Returns true when the change needs the font or palette re-applied.
    pub fn step(self, preferences: &mut TerminalPreferences, forward: bool) -> bool {
        match self {
            Self::FontSize => {
                if forward {
                    preferences.increase_font_size()
                } else {
                    preferences.decrease_font_size()
                }
            }
            Self::CursorStyle => {
                use TerminalCursorStyle::{Bar, Block, Underline};
                let order = [Bar, Block, Underline];
                let at = order
                    .iter()
                    .position(|style| *style == preferences.cursor_style())
                    .unwrap_or(0);
                let next = (at + if forward { 1 } else { order.len() - 1 }) % order.len();
                preferences.set_cursor_style(order[next]);
                false
            }
            Self::CursorBlink => {
                preferences.set_cursor_blink(!preferences.cursor_blink());
                false
            }
            Self::CopyOnSelect => {
                preferences.set_copy_on_select(!preferences.copy_on_select());
                false
            }
            Self::ConfirmClose => {
                preferences.set_confirm_close_running_process(
                    !preferences.confirm_close_running_process(),
                );
                false
            }
            Self::ColorScheme => {
                let next = preferences.color_scheme().step(forward);
                preferences.set_color_scheme(next);
                true
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PreferencesState {
    selected: usize,
    lines: Vec<(&'static str, String)>,
}

impl PreferencesState {
    pub fn new(preferences: &TerminalPreferences) -> Self {
        let mut state = Self::default();
        state.refresh(preferences);
        state
    }

    pub fn refresh(&mut self, preferences: &TerminalPreferences) {
        self.lines = PREFERENCE_ROWS
            .iter()
            .map(|row| (row.label(), row.value(preferences)))
            .collect();
    }

    pub fn lines(&self) -> &[(&'static str, String)] {
        &self.lines
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn row(&self) -> PreferenceRow {
        PREFERENCE_ROWS[self.selected.min(PREFERENCE_ROWS.len() - 1)]
    }

    pub fn up(&mut self) {
        self.selected = (self.selected + PREFERENCE_ROWS.len() - 1) % PREFERENCE_ROWS.len();
    }

    pub fn down(&mut self) {
        self.selected = (self.selected + 1) % PREFERENCE_ROWS.len();
    }
}

#[cfg(test)]
#[path = "../../tests/unit/overlay_preferences_tests.rs"]
mod tests;
