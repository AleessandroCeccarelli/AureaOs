use aurea_terminal_runtime::{TerminalCursorStyle, TerminalPreferences};

use super::{PreferenceRow, PreferencesState};

#[test]
fn rows_toggle_and_cycle() {
    let mut preferences = TerminalPreferences::default();
    assert!(!preferences.copy_on_select());
    PreferenceRow::CopyOnSelect.step(&mut preferences, true);
    assert!(preferences.copy_on_select());
    PreferenceRow::CursorStyle.step(&mut preferences, true);
    assert_eq!(preferences.cursor_style(), TerminalCursorStyle::Block);
    PreferenceRow::CursorStyle.step(&mut preferences, false);
    PreferenceRow::CursorStyle.step(&mut preferences, false);
    assert_eq!(preferences.cursor_style(), TerminalCursorStyle::Underline);
}

#[test]
fn font_step_reports_the_change() {
    let mut preferences = TerminalPreferences::default();
    assert!(PreferenceRow::FontSize.step(&mut preferences, true));
    assert_eq!(PreferenceRow::FontSize.value(&preferences), "13.0 pt");
}

#[test]
fn selection_wraps_and_lines_follow_values() {
    let mut preferences = TerminalPreferences::default();
    let mut state = PreferencesState::new(&preferences);
    state.up();
    assert_eq!(state.row(), PreferenceRow::ConfirmClose);
    state.down();
    assert_eq!(state.row(), PreferenceRow::FontSize);
    preferences.set_cursor_blink(false);
    state.refresh(&preferences);
    assert_eq!(state.lines()[2].1, "Off");
}
