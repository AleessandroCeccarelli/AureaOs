// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Minimal Dock projection for the system clipboard history affordance.

/// Bounded, privacy-safe state used to decide whether the Dock shows its badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClipboardHistoryDockState {
    available_entries: u16,
}

impl ClipboardHistoryDockState {
    /// Maximum number of retained items the Dock badge will report.
    pub const MAX_BADGE_COUNT: u16 = 500;

    /// Publishes the number of entries actually available from the history service.
    ///
    /// Zero suppresses the affordance entirely; the Dock never shows a permanent
    /// clipboard icon when history is disabled or empty.
    pub fn set_available_entries(&mut self, count: usize) {
        self.available_entries = count.min(Self::MAX_BADGE_COUNT as usize) as u16;
    }

    /// Returns the bounded number of retained entries.
    pub fn available_entries(&self) -> u16 {
        self.available_entries
    }

    /// Whether a clickable badge should be present on the existing Dock surface.
    pub fn badge_visible(&self) -> bool {
        self.available_entries != 0
    }
}

#[cfg(test)]
mod tests {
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
}
