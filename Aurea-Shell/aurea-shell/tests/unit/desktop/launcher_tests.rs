// SPDX-License-Identifier: GPL-3.0-or-later
// Launcher state, query and keyboard-selection behavior.

use super::LauncherState;

#[test]
fn launcher_starts_closed_with_an_empty_query_and_no_selection() {
    let launcher = LauncherState::default();
    assert!(!launcher.is_open());
    assert_eq!(launcher.query(), "");
    assert_eq!(launcher.normalized_query(), "");
    assert_eq!(launcher.selected_result_id(), None);
}

#[test]
fn opening_and_closing_the_launcher_clears_transient_search_state() {
    let mut launcher = LauncherState::default();
    launcher.open();
    launcher.set_query("  Terminal  ");
    launcher.set_result_ids(vec!["org.aurea.terminal".to_owned()]);
    assert!(launcher.is_open());
    assert_eq!(launcher.selected_result_id(), Some("org.aurea.terminal"));
    launcher.close();
    assert!(!launcher.is_open());
    assert_eq!(launcher.query(), "");
    assert!(launcher.selection().result_ids().is_empty());
    assert_eq!(launcher.selected_result_id(), None);
}

#[test]
fn toggle_closes_and_clears_then_reopens_cleanly() {
    let mut launcher = LauncherState::default();
    launcher.toggle();
    launcher.set_query("settings");
    launcher.toggle();
    assert!(!launcher.is_open());
    assert_eq!(launcher.query(), "");
    launcher.toggle();
    assert!(launcher.is_open());
    assert_eq!(launcher.query(), "");
}

#[test]
fn normalized_query_collapses_whitespace_and_ignores_case() {
    let mut launcher = LauncherState::default();
    launcher.set_query("  Aurea   TERMINAL\t");
    assert_eq!(launcher.query(), "  Aurea   TERMINAL");
    assert_eq!(launcher.normalized_query(), "aurea terminal");
}

#[test]
fn changing_query_invalidates_stale_results() {
    let mut launcher = LauncherState::default();
    launcher.set_query("terminal");
    launcher.set_result_ids(vec!["terminal".to_owned()]);
    launcher.set_query("settings");
    assert!(launcher.selection().result_ids().is_empty());
    assert_eq!(launcher.selected_result_id(), None);
}

#[test]
fn result_snapshot_discards_blank_and_duplicate_identifiers() {
    let mut launcher = LauncherState::default();
    launcher.set_result_ids(vec![
        "terminal".to_owned(),
        "".to_owned(),
        "terminal".to_owned(),
        "settings".to_owned(),
        "   ".to_owned(),
    ]);
    assert_eq!(
        launcher.selection().result_ids(),
        &["terminal".to_owned(), "settings".to_owned()]
    );
    assert_eq!(launcher.selected_result_id(), Some("terminal"));
}

#[test]
fn selection_moves_forward_and_wraps() {
    let mut launcher = LauncherState::default();
    launcher.set_result_ids(vec!["one".to_owned(), "two".to_owned()]);
    assert_eq!(launcher.selected_result_id(), Some("one"));
    launcher.select_next();
    assert_eq!(launcher.selected_result_id(), Some("two"));
    launcher.select_next();
    assert_eq!(launcher.selected_result_id(), Some("one"));
}

#[test]
fn selection_moves_backward_and_wraps() {
    let mut launcher = LauncherState::default();
    launcher.set_result_ids(vec!["one".to_owned(), "two".to_owned()]);
    launcher.select_previous();
    assert_eq!(launcher.selected_result_id(), Some("two"));
    launcher.select_previous();
    assert_eq!(launcher.selected_result_id(), Some("one"));
}

#[test]
fn first_and_last_selection_are_available_for_home_and_end_keys() {
    let mut launcher = LauncherState::default();
    launcher.set_result_ids(vec!["one".to_owned(), "two".to_owned(), "three".to_owned()]);
    launcher.select_last();
    assert_eq!(launcher.selected_result_id(), Some("three"));
    launcher.select_first();
    assert_eq!(launcher.selected_result_id(), Some("one"));
}

#[test]
fn empty_results_never_produce_a_selection() {
    let mut launcher = LauncherState::default();
    launcher.set_result_ids(Vec::<String>::new());
    launcher.select_next();
    launcher.select_previous();
    launcher.select_first();
    launcher.select_last();
    assert_eq!(launcher.selected_result_id(), None);
    assert_eq!(launcher.selection().selected_index(), None);
}

#[test]
fn clearing_results_preserves_the_query() {
    let mut launcher = LauncherState::default();
    launcher.set_query("terminal");
    launcher.set_result_ids(vec!["terminal".to_owned()]);
    launcher.clear_results();
    assert_eq!(launcher.query(), "terminal");
    assert_eq!(launcher.selected_result_id(), None);
}
