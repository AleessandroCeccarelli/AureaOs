// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::desktop_interaction::{
    SETTINGS_TEXT_FIELD_MAX_CHARS, SettingsField, SettingsTextFieldController,
};

#[test]
fn typing_without_a_field_does_nothing() {
    let field = SettingsTextFieldController::default();
    field.push_character('a');
    assert_eq!(field.active(), None);
    assert_eq!(field.revision(), 0);
}

#[test]
fn begin_type_and_submit() {
    let field = SettingsTextFieldController::default();
    field.begin(SettingsField::PushServer, "https://ntf");
    "y.sh".chars().for_each(|c| field.push_character(c));
    assert_eq!(
        field.text_of(SettingsField::PushServer).as_deref(),
        Some("https://ntfy.sh")
    );
    assert_eq!(
        field.submit(),
        Some((SettingsField::PushServer, "https://ntfy.sh".to_owned()))
    );
    assert_eq!(field.active(), None);
    assert_eq!(field.submit(), None);
}

#[test]
fn cancel_discards_the_text() {
    let field = SettingsTextFieldController::default();
    field.begin(SettingsField::PushServer, "abc");
    field.cancel();
    assert_eq!(field.text_of(SettingsField::PushServer), None);
}

#[test]
fn control_characters_and_overflow_are_ignored() {
    let field = SettingsTextFieldController::default();
    field.begin(SettingsField::PushServer, "");
    field.push_character('\n');
    field.push_character('\u{7f}');
    assert_eq!(
        field.text_of(SettingsField::PushServer).as_deref(),
        Some("")
    );
    for _ in 0..SETTINGS_TEXT_FIELD_MAX_CHARS + 10 {
        field.push_character('x');
    }
    let text = field.text_of(SettingsField::PushServer).unwrap();
    assert_eq!(text.chars().count(), SETTINGS_TEXT_FIELD_MAX_CHARS);
}

#[test]
fn backspace_removes_a_whole_grapheme() {
    let field = SettingsTextFieldController::default();
    field.begin(SettingsField::PushServer, "ae\u{301}");
    field.delete_previous_grapheme();
    assert_eq!(
        field.text_of(SettingsField::PushServer).as_deref(),
        Some("a")
    );
}

#[test]
fn ctrl_backspace_removes_a_word_and_clear_empties() {
    let field = SettingsTextFieldController::default();
    field.begin(SettingsField::PushServer, "one two  ");
    field.delete_previous_word();
    assert_eq!(
        field.text_of(SettingsField::PushServer).as_deref(),
        Some("one")
    );
    field.clear();
    assert_eq!(
        field.text_of(SettingsField::PushServer).as_deref(),
        Some("")
    );
}

#[test]
fn revision_moves_only_on_real_changes() {
    let field = SettingsTextFieldController::default();
    field.begin(SettingsField::PushServer, "");
    let before = field.revision();
    field.delete_previous_grapheme();
    field.clear();
    assert_eq!(field.revision(), before);
    field.push_character('a');
    assert_ne!(field.revision(), before);
}

#[test]
fn keyboard_layout_search_field_keeps_its_own_text() {
    let field = SettingsTextFieldController::default();
    field.begin(SettingsField::KeyboardLayoutSearch, "ital");
    field.push_character('i');
    assert_eq!(
        field
            .text_of(SettingsField::KeyboardLayoutSearch)
            .as_deref(),
        Some("itali")
    );
    assert_eq!(
        field.submit(),
        Some((SettingsField::KeyboardLayoutSearch, "itali".to_owned()))
    );
}
