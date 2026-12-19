// SPDX-License-Identifier: GPL-3.0-or-later
// Launcher query editing and normalization tests.

use super::{LauncherQuery, MAX_LAUNCHER_QUERY_CHARACTERS};

#[test]
fn normalization_collapses_whitespace_and_ignores_case() {
    let mut query = LauncherQuery::default();
    query.set("  Aurea   TERMINAL\t");
    assert_eq!(query.as_str(), "  Aurea   TERMINAL");
    assert_eq!(query.normalized(), "aurea terminal");
}

#[test]
fn insertion_appends_printable_unicode_text() {
    let mut query = LauncherQuery::default();
    query.insert("Caffè 東京");
    assert_eq!(query.as_str(), "Caffè 東京");
}

#[test]
fn insertion_ignores_control_characters() {
    let mut query = LauncherQuery::default();
    query.insert("au\nrea\t os");
    assert_eq!(query.as_str(), "aurea os");
}

#[test]
fn backspace_removes_one_unicode_scalar_without_corrupting_text() {
    let mut query = LauncherQuery::default();
    query.set("Aurea界");
    query.backspace();
    assert_eq!(query.as_str(), "Aurea");
}

#[test]
fn deleting_previous_word_removes_trailing_whitespace_and_word() {
    let mut query = LauncherQuery::default();
    query.set("Aurea   Terminal  ");
    query.delete_previous_word();
    assert_eq!(query.as_str(), "Aurea");
}

#[test]
fn deleting_previous_word_clears_a_single_word() {
    let mut query = LauncherQuery::default();
    query.set("Terminal");
    query.delete_previous_word();
    assert_eq!(query.as_str(), "");
}

#[test]
fn query_is_bounded_to_the_documented_character_limit() {
    let mut query = LauncherQuery::default();
    query.insert(&"x".repeat(MAX_LAUNCHER_QUERY_CHARACTERS + 20));
    assert_eq!(
        query.as_str().chars().count(),
        MAX_LAUNCHER_QUERY_CHARACTERS
    );
}

#[test]
fn set_also_filters_controls_and_enforces_the_limit() {
    let mut query = LauncherQuery::default();
    query.set(format!("a\nb{}", "x".repeat(MAX_LAUNCHER_QUERY_CHARACTERS)));
    assert_eq!(
        query.as_str().chars().count(),
        MAX_LAUNCHER_QUERY_CHARACTERS
    );
    assert!(!query.as_str().contains('\n'));
}

#[test]
fn clear_removes_all_query_text() {
    let mut query = LauncherQuery::default();
    query.set("terminal");
    query.clear();
    assert_eq!(query.as_str(), "");
}
