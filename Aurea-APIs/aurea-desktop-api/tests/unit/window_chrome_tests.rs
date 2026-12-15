// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/window_chrome.rs.
use super::*;

    #[test]
    fn caption_controls_have_the_canonical_left_to_right_order() {
        assert_eq!(
            caption_action_at(0.0, 18.0, 800.0, 600.0),
            Some(WindowCaptionAction::Close)
        );
        assert_eq!(
            caption_action_at(46.0, 18.0, 800.0, 600.0),
            Some(WindowCaptionAction::Minimize)
        );
        assert_eq!(
            caption_action_at(92.0, 18.0, 800.0, 600.0),
            Some(WindowCaptionAction::ToggleMaximize)
        );
    }

    #[test]
    fn caption_control_edges_do_not_overlap() {
        assert_eq!(
            caption_action_at(45.999, 18.0, 800.0, 600.0),
            Some(WindowCaptionAction::Close)
        );
        assert_eq!(
            caption_action_at(91.999, 18.0, 800.0, 600.0),
            Some(WindowCaptionAction::Minimize)
        );
        assert_eq!(
            caption_action_at(137.999, 18.0, 800.0, 600.0),
            Some(WindowCaptionAction::ToggleMaximize)
        );
        assert_eq!(caption_action_at(138.0, 18.0, 800.0, 600.0), None);
    }

    #[test]
    fn caption_controls_reject_points_outside_the_bar_or_invalid_windows() {
        assert_eq!(caption_action_at(10.0, 36.0, 800.0, 600.0), None);
        assert_eq!(caption_action_at(10.0, 18.0, 120.0, 600.0), None);
        assert_eq!(caption_action_at(f64::NAN, 18.0, 800.0, 600.0), None);
    }

    #[test]
    fn draggable_title_region_starts_after_the_three_controls() {
        assert!(!caption_drag_region_contains(137.999, 18.0, 800.0, 600.0));
        assert!(caption_drag_region_contains(138.0, 18.0, 800.0, 600.0));
        assert!(!caption_drag_region_contains(138.0, 36.0, 800.0, 600.0));
    }
