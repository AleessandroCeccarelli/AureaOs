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
