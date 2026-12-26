// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-screen/src/search.rs.
use super::*;
use aurea_terminal_vt::VtAction;

fn screen_with_text(rows: usize, columns: usize, history: usize, text: &str) -> TerminalScreen {
    let mut screen = TerminalScreen::new(rows, columns, history).unwrap();
    for character in text.chars() {
        if character == '\n' {
            screen.apply(&VtAction::Execute(0x0A));
            screen.apply(&VtAction::Execute(0x0D));
        } else {
            screen.apply(&VtAction::Print(character));
        }
    }
    screen
}

#[test]
fn searches_scrollback_and_visible_rows_oldest_first() {
    let screen = screen_with_text(2, 8, 4, "needle\nother\nneedle");
    let results = screen.search("needle", true);
    assert_eq!(results.matches().len(), 2);
    assert_eq!(
        results.matches()[0].start,
        SearchPoint { row: 0, column: 0 }
    );
    assert_eq!(
        results.matches()[1].start,
        SearchPoint { row: 2, column: 0 }
    );
}

#[test]
fn case_sensitivity_is_configurable() {
    let screen = screen_with_text(1, 16, 0, "AureaOS aureaos");
    assert_eq!(screen.search("aureaos", true).matches().len(), 1);
    assert_eq!(screen.search("aureaos", false).matches().len(), 2);
}

#[test]
fn maps_wide_grapheme_match_to_terminal_cells() {
    let screen = screen_with_text(1, 8, 0, "界x");
    let found = screen.search("界x", true);
    assert_eq!(found.matches()[0].start.column, 0);
    assert_eq!(found.matches()[0].end.column, 2);
}

#[test]
fn overlapping_matches_are_preserved() {
    let screen = screen_with_text(1, 16, 0, "banana");
    let found = screen.search("ana", true);
    assert_eq!(found.matches().len(), 2);
    assert_eq!(found.matches()[0].start.column, 1);
    assert_eq!(found.matches()[1].start.column, 3);
}

#[test]
fn first_match_is_selected_immediately() {
    let screen = screen_with_text(1, 16, 0, "x x");
    let found = screen.search("x", true);
    assert_eq!(found.current_index(), Some(0));
    assert_eq!(found.current().unwrap().start.column, 0);
}

#[test]
fn navigation_wraps_in_both_directions() {
    let screen = screen_with_text(1, 16, 0, "x x x");
    let mut found = screen.search("x", true);
    assert_eq!(found.current().unwrap().start.column, 0);
    assert_eq!(found.next_match().unwrap().start.column, 2);
    assert_eq!(found.next_match().unwrap().start.column, 4);
    assert_eq!(found.next_match().unwrap().start.column, 0);
    assert_eq!(found.previous_match().unwrap().start.column, 4);
}

#[test]
fn empty_query_and_no_match_are_safe() {
    let screen = screen_with_text(1, 8, 0, "AureaOS");
    assert!(screen.search("", true).is_empty());
    let mut missing = screen.search("missing", false);
    assert!(missing.next_match().is_none());
    assert!(missing.previous_match().is_none());
}

#[test]
fn does_not_match_across_line_boundaries() {
    let screen = screen_with_text(2, 8, 0, "abc\ndef");
    assert!(screen.search("cde", true).is_empty());
}

#[test]
fn whole_word_mode_ignores_matches_inside_longer_words() {
    let screen = screen_with_text(3, 24, 4, "cat concatenate cat");
    let options = SearchOptions {
        whole_word: true,
        case_sensitive: true,
        ..SearchOptions::default()
    };
    let results = screen.search_with("cat", options);
    let columns: Vec<_> = results.matches().iter().map(|m| m.start.column).collect();
    assert_eq!(columns, vec![0, 16]);
    assert_eq!(screen.search("cat", true).matches().len(), 3);
}

#[test]
fn regex_mode_finds_patterns_and_reports_invalid_ones() {
    let screen = screen_with_text(3, 24, 4, "error 404 and error 500");
    let options = SearchOptions {
        regex: true,
        case_sensitive: true,
        ..SearchOptions::default()
    };
    let results = screen.search_with(r"error \d{3}", options);
    assert_eq!(results.matches().len(), 2);
    assert_eq!(results.matches()[0].end.column, 8);
    assert!(!results.is_invalid_pattern());
    let broken = screen.search_with("error (", options);
    assert!(broken.is_invalid_pattern() && broken.is_empty());
}

#[test]
fn pattern_search_honours_the_case_option_and_skips_empty_matches() {
    let screen = screen_with_text(2, 16, 2, "Alpha alpha");
    let regex = SearchOptions {
        regex: true,
        ..SearchOptions::default()
    };
    assert_eq!(screen.search_with("alpha", regex).matches().len(), 2);
    let strict = SearchOptions {
        case_sensitive: true,
        ..regex
    };
    assert_eq!(screen.search_with("alpha", strict).matches().len(), 1);
    assert!(screen.search_with("x*", strict).is_empty());
}

#[test]
fn literal_mode_through_search_with_matches_the_plain_search() {
    let screen = screen_with_text(2, 16, 2, "banana");
    let plain = screen.search("ana", true);
    let with = screen.search_with(
        "ana",
        SearchOptions {
            case_sensitive: true,
            ..SearchOptions::default()
        },
    );
    assert_eq!(plain, with);
}
