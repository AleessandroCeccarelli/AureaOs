// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/dock/clipboard_history.rs.
use super::ClipboardHistoryDockState;

    #[test]
    fn badge_is_hidden_when_history_is_empty_or_disabled() {
        let mut state = ClipboardHistoryDockState::default();
        assert!(!state.badge_visible());
        state.set_available_entries(3);
        assert!(state.badge_visible());
        state.set_available_entries(0);
        assert!(!state.badge_visible());
    }

    #[test]
    fn badge_count_is_bounded_to_history_capacity() {
        let mut state = ClipboardHistoryDockState::default();
        state.set_available_entries(usize::MAX);
        assert_eq!(
            state.available_entries(),
            ClipboardHistoryDockState::MAX_BADGE_COUNT
        );
    }
