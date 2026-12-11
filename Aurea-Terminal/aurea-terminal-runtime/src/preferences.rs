// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validated application-level preferences shared by newly created tabs.
//!
//! Persistence and graphical controls belong to the application/Shell layer.
//! This module owns the canonical defaults and bounds so UI code cannot
//! accidentally pass unreasonable dimensions or memory budgets to the runtime.

/// Smallest supported terminal font size, in tenths of a point.
pub const MIN_TERMINAL_FONT_SIZE_TENTHS: u16 = 80;
/// Largest supported terminal font size, in tenths of a point.
pub const MAX_TERMINAL_FONT_SIZE_TENTHS: u16 = 320;
/// Maximum retained scrollback rows for one terminal tab.
pub const MAX_TERMINAL_SCROLLBACK_LINES: usize = 100_000;
/// Default retained scrollback rows for one terminal tab.
pub const DEFAULT_TERMINAL_SCROLLBACK_LINES: usize = 10_000;

/// Visual cursor shape. Rendering and animation are handled by the frontend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TerminalCursorStyle {
    /// A vertical bar, suitable for modern desktop terminals.
    #[default]
    Bar,
    /// A filled block matching classic terminal behavior.
    Block,
    /// An underline beneath the insertion point.
    Underline,
}

/// Canonical application preferences for Aurea Terminal.
///
/// These settings are shared defaults. A frontend may layer per-window or
/// per-tab overrides on top, without mutating the system-wide settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalPreferences {
    font_size_tenths: u16,
    scrollback_lines: usize,
    cursor_style: TerminalCursorStyle,
    cursor_blink: bool,
    copy_on_select: bool,
    confirm_close_running_process: bool,
}

impl Default for TerminalPreferences {
    fn default() -> Self {
        Self {
            font_size_tenths: 120,
            scrollback_lines: DEFAULT_TERMINAL_SCROLLBACK_LINES,
            cursor_style: TerminalCursorStyle::Bar,
            cursor_blink: true,
            copy_on_select: false,
            confirm_close_running_process: true,
        }
    }
}

impl TerminalPreferences {
    /// Current font size in points.
    pub fn font_size_points(&self) -> f32 {
        f32::from(self.font_size_tenths) / 10.0
    }

    /// Font size stored as tenths of a point to avoid floating-point drift.
    pub const fn font_size_tenths(&self) -> u16 {
        self.font_size_tenths
    }

    /// Update font size. Returns false and preserves the previous value when
    /// the requested size is outside the supported 8–32 pt range.
    pub fn set_font_size_tenths(&mut self, value: u16) -> bool {
        if !(MIN_TERMINAL_FONT_SIZE_TENTHS..=MAX_TERMINAL_FONT_SIZE_TENTHS).contains(&value) {
            return false;
        }
        self.font_size_tenths = value;
        true
    }

    /// Increase the font size by one point, clamped to the supported range.
    pub fn increase_font_size(&mut self) -> bool {
        let next = self
            .font_size_tenths
            .saturating_add(10)
            .min(MAX_TERMINAL_FONT_SIZE_TENTHS);
        self.set_font_size_tenths(next)
    }

    /// Decrease the font size by one point, clamped to the supported range.
    pub fn decrease_font_size(&mut self) -> bool {
        let next = self
            .font_size_tenths
            .saturating_sub(10)
            .max(MIN_TERMINAL_FONT_SIZE_TENTHS);
        self.set_font_size_tenths(next)
    }

    /// Restore the application default font size.
    pub fn reset_font_size(&mut self) -> bool {
        self.set_font_size_tenths(120)
    }

    pub const fn scrollback_lines(&self) -> usize {
        self.scrollback_lines
    }

    /// Update the scrollback retention budget in complete rows.
    pub fn set_scrollback_lines(&mut self, value: usize) -> bool {
        if value > MAX_TERMINAL_SCROLLBACK_LINES {
            return false;
        }
        self.scrollback_lines = value;
        true
    }

    pub const fn cursor_style(&self) -> TerminalCursorStyle {
        self.cursor_style
    }

    pub fn set_cursor_style(&mut self, value: TerminalCursorStyle) {
        self.cursor_style = value;
    }

    pub const fn cursor_blink(&self) -> bool {
        self.cursor_blink
    }

    pub fn set_cursor_blink(&mut self, value: bool) {
        self.cursor_blink = value;
    }

    pub const fn copy_on_select(&self) -> bool {
        self.copy_on_select
    }

    pub fn set_copy_on_select(&mut self, value: bool) {
        self.copy_on_select = value;
    }

    pub const fn confirm_close_running_process(&self) -> bool {
        self.confirm_close_running_process
    }

    pub fn set_confirm_close_running_process(&mut self, value: bool) {
        self.confirm_close_running_process = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sensible_for_a_modern_terminal() {
        let preferences = TerminalPreferences::default();
        assert_eq!(preferences.font_size_tenths(), 120);
        assert_eq!(
            preferences.scrollback_lines(),
            DEFAULT_TERMINAL_SCROLLBACK_LINES
        );
        assert_eq!(preferences.cursor_style(), TerminalCursorStyle::Bar);
        assert!(preferences.cursor_blink());
        assert!(!preferences.copy_on_select());
        assert!(preferences.confirm_close_running_process());
    }

    #[test]
    fn font_size_rejects_out_of_range_values_without_mutating_state() {
        let mut preferences = TerminalPreferences::default();
        assert!(!preferences.set_font_size_tenths(MIN_TERMINAL_FONT_SIZE_TENTHS - 1));
        assert!(!preferences.set_font_size_tenths(MAX_TERMINAL_FONT_SIZE_TENTHS + 1));
        assert_eq!(preferences.font_size_tenths(), 120);
        assert!(preferences.set_font_size_tenths(145));
        assert_eq!(preferences.font_size_points(), 14.5);
    }

    #[test]
    fn scrollback_rejects_excessive_retention_without_mutating_state() {
        let mut preferences = TerminalPreferences::default();
        assert!(!preferences.set_scrollback_lines(MAX_TERMINAL_SCROLLBACK_LINES + 1));
        assert_eq!(
            preferences.scrollback_lines(),
            DEFAULT_TERMINAL_SCROLLBACK_LINES
        );
        assert!(preferences.set_scrollback_lines(0));
        assert_eq!(preferences.scrollback_lines(), 0);
    }

    #[test]
    fn visual_and_interaction_preferences_are_independently_configurable() {
        let mut preferences = TerminalPreferences::default();
        preferences.set_cursor_style(TerminalCursorStyle::Underline);
        preferences.set_cursor_blink(false);
        preferences.set_copy_on_select(true);
        preferences.set_confirm_close_running_process(false);
        assert_eq!(preferences.cursor_style(), TerminalCursorStyle::Underline);
        assert!(!preferences.cursor_blink());
        assert!(preferences.copy_on_select());
        assert!(!preferences.confirm_close_running_process());
    }
}
