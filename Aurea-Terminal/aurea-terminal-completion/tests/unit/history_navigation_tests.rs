// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-completion/src/history_navigation.rs.
use super::*;

    #[test]
    fn previous_and_next_restore_original_draft() {
        let history = SessionHistory::default();
        history.record_submitted("git status");
        history.record_submitted("git switch main");
        let mut navigation = HistoryNavigator::new();

        assert_eq!(
            navigation.previous(&history, "git s").as_deref(),
            Some("git switch main")
        );
        assert_eq!(
            navigation.previous(&history, "git switch main").as_deref(),
            Some("git status")
        );
        assert_eq!(
            navigation.previous(&history, "git status").as_deref(),
            Some("git status")
        );
        assert_eq!(navigation.newer().as_deref(), Some("git switch main"));
        assert_eq!(navigation.newer().as_deref(), Some("git s"));
        assert!(!navigation.is_active());
    }

    #[test]
    fn no_matching_prefix_leaves_navigation_inactive() {
        let history = SessionHistory::default();
        history.record_submitted("cargo check");
        let mut navigation = HistoryNavigator::new();
        assert_eq!(navigation.previous(&history, "git"), None);
        assert!(!navigation.is_active());
    }

    #[test]
    fn reset_discards_the_old_navigation_snapshot() {
        let history = SessionHistory::default();
        history.record_submitted("echo old");
        let mut navigation = HistoryNavigator::new();
        assert_eq!(
            navigation.previous(&history, "echo").as_deref(),
            Some("echo old")
        );
        navigation.reset();
        history.record_submitted("echo new");
        assert_eq!(
            navigation.previous(&history, "echo").as_deref(),
            Some("echo new")
        );
    }
