// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-screen/src/selection.rs.
use super::*;
    use aurea_terminal_vt::VtAction;

    fn screen_with_text(rows: usize, columns: usize, text: &str) -> TerminalScreen {
        let mut screen = TerminalScreen::new(rows, columns, 16).unwrap();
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
    fn extracts_forward_and_reverse_selection_identically() {
        let screen = screen_with_text(2, 8, "hello");
        let forward = TerminalSelection::new(SelectionPoint::new(0, 1), SelectionPoint::new(0, 3));
        let reverse = TerminalSelection::new(SelectionPoint::new(0, 3), SelectionPoint::new(0, 1));
        assert_eq!(forward.selected_text(&screen), "ell");
        assert_eq!(reverse.selected_text(&screen), "ell");
    }

    #[test]
    fn preserves_row_breaks_and_trims_trailing_blanks() {
        let screen = screen_with_text(2, 8, "one\ntwo");
        let selection =
            TerminalSelection::new(SelectionPoint::new(0, 0), SelectionPoint::new(1, 7));
        assert_eq!(selection.selected_text(&screen), "one\ntwo");
    }

    #[test]
    fn keeps_wide_grapheme_once() {
        let screen = screen_with_text(1, 8, "界");
        let selection =
            TerminalSelection::new(SelectionPoint::new(0, 0), SelectionPoint::new(0, 1));
        assert_eq!(selection.selected_text(&screen), "界");
    }

    #[test]
    fn selecting_only_a_wide_grapheme_continuation_includes_the_grapheme() {
        let screen = screen_with_text(1, 8, "👍🏽");
        let selection = TerminalSelection::collapsed(SelectionPoint::new(0, 1));
        assert_eq!(selection.selected_text(&screen), "👍🏽");
    }

    #[test]
    fn selection_starting_on_continuation_keeps_wide_grapheme_and_following_text() {
        let screen = screen_with_text(1, 8, "👍🏽x");
        let selection =
            TerminalSelection::new(SelectionPoint::new(0, 1), SelectionPoint::new(0, 2));
        assert_eq!(selection.selected_text(&screen), "👍🏽x");
    }

    #[test]
    fn selects_across_scrollback_and_visible_grid() {
        let screen = screen_with_text(2, 8, "one\ntwo\nthree");
        let selection =
            TerminalSelection::new(SelectionPoint::new(0, 1), SelectionPoint::new(2, 2));
        assert_eq!(selection.selected_history_text(&screen), "ne\ntwo\nthr");
    }

    #[test]
    fn history_selection_normalizes_wide_grapheme_continuation() {
        let screen = screen_with_text(2, 8, "界\nnext");
        let selection = TerminalSelection::collapsed(SelectionPoint::new(0, 1));
        assert_eq!(selection.selected_history_text(&screen), "界");
    }

    #[test]
    fn clamps_coordinates_after_resize() {
        let screen = screen_with_text(1, 4, "test");
        let selection =
            TerminalSelection::new(SelectionPoint::new(99, 99), SelectionPoint::new(99, 99));
        assert_eq!(selection.selected_text(&screen), "t");
    }
