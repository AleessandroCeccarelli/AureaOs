// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/compositor/desktop_click_tracker.rs.
use super::*;

    #[test]
    fn recognizes_two_clicks_on_the_same_item() {
        let start = Instant::now();
        let mut tracker = DesktopClickTracker::default();

        assert!(!tracker.record("system:trash", 10.0, 20.0, start));
        assert!(tracker.record(
            "system:trash",
            12.0,
            21.0,
            start + Duration::from_millis(250)
        ));
    }

    #[test]
    fn different_items_do_not_form_a_double_click() {
        let start = Instant::now();
        let mut tracker = DesktopClickTracker::default();

        assert!(!tracker.record("system:trash", 10.0, 20.0, start));
        assert!(!tracker.record(
            "home:documents",
            10.0,
            20.0,
            start + Duration::from_millis(100)
        ));
    }

    #[test]
    fn click_after_interval_starts_a_new_sequence() {
        let start = Instant::now();
        let mut tracker = DesktopClickTracker::default();

        assert!(!tracker.record("system:trash", 10.0, 20.0, start));
        assert!(!tracker.record(
            "system:trash",
            10.0,
            20.0,
            start + DEFAULT_DOUBLE_CLICK_INTERVAL + Duration::from_millis(1)
        ));
    }

    #[test]
    fn excessive_pointer_distance_does_not_form_a_double_click() {
        let start = Instant::now();
        let mut tracker = DesktopClickTracker::default();

        assert!(!tracker.record("system:trash", 10.0, 20.0, start));
        assert!(!tracker.record(
            "system:trash",
            15.0,
            20.0,
            start + Duration::from_millis(100)
        ));
    }

    #[test]
    fn reset_cancels_the_pending_first_click() {
        let start = Instant::now();
        let mut tracker = DesktopClickTracker::default();

        assert!(!tracker.record("system:trash", 10.0, 20.0, start));
        tracker.reset();
        assert!(!tracker.record(
            "system:trash",
            10.0,
            20.0,
            start + Duration::from_millis(100)
        ));
    }

    #[test]
    fn configured_interval_changes_recognition_and_resets_pending_click() {
        let start = Instant::now();
        let mut tracker = DesktopClickTracker::default();
        assert!(!tracker.record("system:trash", 10.0, 20.0, start));
        tracker.set_interval(Duration::from_millis(700));
        assert_eq!(tracker.interval(), Duration::from_millis(700));
        assert!(!tracker.record(
            "system:trash",
            10.0,
            20.0,
            start + Duration::from_millis(100)
        ));
        assert!(tracker.record(
            "system:trash",
            10.0,
            20.0,
            start + Duration::from_millis(650)
        ));
    }

    #[test]
    fn configured_interval_is_clamped_to_safe_bounds() {
        let mut tracker = DesktopClickTracker::default();
        tracker.set_interval(Duration::from_millis(1));
        assert_eq!(tracker.interval(), MIN_DOUBLE_CLICK_INTERVAL);
        tracker.set_interval(Duration::from_secs(5));
        assert_eq!(tracker.interval(), MAX_DOUBLE_CLICK_INTERVAL);
    }

    #[test]
    fn triple_click_is_one_double_click_followed_by_a_new_first_click() {
        let start = Instant::now();
        let mut tracker = DesktopClickTracker::default();

        assert!(!tracker.record("system:trash", 10.0, 20.0, start));
        assert!(tracker.record(
            "system:trash",
            10.0,
            20.0,
            start + Duration::from_millis(100)
        ));
        assert!(!tracker.record(
            "system:trash",
            10.0,
            20.0,
            start + Duration::from_millis(200)
        ));
    }
