// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-runtime/src/preferences.rs.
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
