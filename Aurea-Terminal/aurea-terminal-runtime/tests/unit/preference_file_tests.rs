// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::TerminalColorScheme;

fn customized() -> TerminalPreferences {
    let mut preferences = TerminalPreferences::default();
    preferences.set_font_size_tenths(150);
    preferences.set_scrollback_lines(5_000);
    preferences.set_cursor_style(TerminalCursorStyle::Underline);
    preferences.set_cursor_blink(false);
    preferences.set_copy_on_select(true);
    preferences.set_confirm_close_running_process(false);
    preferences.set_color_scheme(TerminalColorScheme::SolarizedDark);
    preferences
}

#[test]
fn every_preference_survives_a_round_trip() {
    let preferences = customized();
    assert_eq!(
        parse_preferences(&render_preferences(&preferences)),
        preferences
    );
}

#[test]
fn an_empty_or_garbled_file_means_the_defaults() {
    assert_eq!(parse_preferences(""), TerminalPreferences::default());
    assert_eq!(
        parse_preferences("\u{0}\u{1}not a file\n===\n=\n"),
        TerminalPreferences::default()
    );
}

#[test]
fn out_of_range_and_unknown_values_are_skipped_individually() {
    let parsed = parse_preferences(
        "# comment\nfont_size_tenths=9000\nscrollback_lines=99999999999\ncursor_style=comet\n\
         cursor_blink=maybe\nfuture_key=1\ncopy_on_select=true\n",
    );
    let mut expected = TerminalPreferences::default();
    expected.set_copy_on_select(true);
    assert_eq!(parsed, expected);
}

#[test]
fn whitespace_around_keys_and_values_is_tolerated() {
    let parsed = parse_preferences("  font_size_tenths = 140  \n cursor_style = block \n");
    assert_eq!(parsed.font_size_tenths(), 140);
    assert_eq!(parsed.cursor_style(), TerminalCursorStyle::Block);
}

#[test]
fn an_unknown_colour_scheme_keeps_the_default() {
    let parsed = parse_preferences("color_scheme=neon-nightmare\n");
    assert_eq!(parsed.color_scheme(), TerminalColorScheme::Aurea);
}
