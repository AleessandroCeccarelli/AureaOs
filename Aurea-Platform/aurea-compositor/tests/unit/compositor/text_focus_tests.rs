// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/compositor/text_focus.rs.
use super::TextFocusTracker;
    use aurea_desktop_api::text_services::TextTargetGeneration;

    #[test]
    fn keyboard_focus_transition_invalidates_previous_snapshot() {
        let mut tracker = TextFocusTracker::default();
        tracker.keyboard_focus_changed();
        let before = TextTargetGeneration::from_compositor(0, 0);
        let after = TextTargetGeneration::from_compositor(1, 0);

        assert!(!before.matches(after));
        assert_eq!(tracker.keyboard_focus_generation, 1);
    }

    #[test]
    fn repeated_focus_notifications_advance_monotonically() {
        let mut tracker = TextFocusTracker::default();
        tracker.keyboard_focus_changed();
        tracker.keyboard_focus_changed();

        assert_eq!(tracker.keyboard_focus_generation, 2);
    }

    #[test]
    fn text_input_lifecycle_transition_invalidates_same_resource_target() {
        let mut tracker = TextFocusTracker::default();

        let before = TextTargetGeneration::from_compositor(
            tracker.keyboard_focus_generation,
            tracker.text_input_generation,
        );

        tracker.text_input_lifecycle_changed();

        let after = TextTargetGeneration::from_compositor(
            tracker.keyboard_focus_generation,
            tracker.text_input_generation,
        );

        assert!(!before.matches(after));
        assert_eq!(tracker.text_input_generation, 1);
        assert_eq!(tracker.active_text_input, None);
    }

    #[test]
    fn consecutive_lifecycle_transitions_each_advance_generation() {
        let mut tracker = TextFocusTracker::default();

        tracker.text_input_lifecycle_changed();
        tracker.text_input_lifecycle_changed();

        assert_eq!(tracker.text_input_generation, 2);
    }
