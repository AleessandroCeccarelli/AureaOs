// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-screen/src/viewport.rs.
use super::*;

    #[test]
    fn starts_following_output_at_the_bottom() {
        let viewport = TerminalViewport::new();
        assert!(viewport.is_following_output());
        assert_eq!(viewport.visible_range(100, 24), 76..100);
    }

    #[test]
    fn scrolling_up_clamps_to_oldest_retained_row() {
        let mut viewport = TerminalViewport::new();
        viewport.scroll_up(500, 100, 24);
        assert_eq!(viewport.rows_from_bottom(), 76);
        assert_eq!(viewport.visible_range(100, 24), 0..24);
    }

    #[test]
    fn scrolling_down_resumes_follow_output_at_zero() {
        let mut viewport = TerminalViewport::new();
        viewport.scroll_up(20, 100, 24);
        viewport.scroll_down(20);
        assert!(viewport.is_following_output());
        assert_eq!(viewport.visible_range(100, 24), 76..100);
    }

    #[test]
    fn search_navigation_can_reveal_a_match_in_history() {
        let mut viewport = TerminalViewport::new();
        viewport.scroll_to_row(30, 100, 24);
        assert_eq!(viewport.visible_range(100, 24), 7..31);
    }

    #[test]
    fn search_match_can_move_viewport_to_history_row() {
        let mut viewport = TerminalViewport::new();
        viewport.reveal_match(
            &SearchMatch {
                start: crate::SearchPoint { row: 30, column: 4 },
                end: crate::SearchPoint { row: 30, column: 9 },
            },
            100,
            24,
        );
        assert!(viewport.visible_range(100, 24).contains(&30));
    }

    #[test]
    fn small_history_and_zero_height_are_safe() {
        let mut viewport = TerminalViewport::new();
        viewport.scroll_up(10, 3, 24);
        assert_eq!(viewport.visible_range(3, 24), 0..3);
        viewport.scroll_to_row(1, 3, 0);
        assert_eq!(viewport.visible_range(3, 0), 0..0);
        assert!(viewport.is_following_output());
    }

    #[test]
    fn clamp_handles_eviction_and_resize() {
        let mut viewport = TerminalViewport::new();
        viewport.scroll_up(40, 100, 20);
        viewport.clamp(30, 20);
        assert_eq!(viewport.rows_from_bottom(), 10);
        viewport.clamp(10, 20);
        assert_eq!(viewport.rows_from_bottom(), 0);
    }
