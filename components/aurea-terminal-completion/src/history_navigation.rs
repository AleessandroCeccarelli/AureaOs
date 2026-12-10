// SPDX-License-Identifier: GPL-3.0-or-later
//! Stateful, per-input-line navigation through one terminal session's history.

use crate::{HistoryEntry, SessionHistory};

/// Keeps the original edit line while the user browses matching history entries.
/// Create one navigator for each active command-line editing interaction.
#[derive(Clone, Debug, Default)]
pub struct HistoryNavigator {
    matches: Vec<HistoryEntry>,
    index: Option<usize>,
    draft: Option<String>,
    active_prefix: Option<String>,
}

impl HistoryNavigator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Move to the previous matching command. The first call snapshots the
    /// current line as the draft and captures a stable history result set.
    pub fn previous(&mut self, history: &SessionHistory, current_line: &str) -> Option<String> {
        if self.index.is_none() {
            if self.active_prefix.is_none() {
                self.draft = Some(current_line.to_owned());
                self.active_prefix = Some(current_line.to_owned());
                self.matches = if current_line.is_empty() {
                    history.latest(2_000)
                } else {
                    history.matching_prefix(current_line, 2_000)
                };
            }
            if self.matches.is_empty() {
                return None;
            }
            self.index = Some(0);
            return self.matches.first().map(|entry| entry.command.clone());
        }

        let index = self.index?;
        let next = (index + 1).min(self.matches.len().saturating_sub(1));
        self.index = Some(next);
        self.matches.get(next).map(|entry| entry.command.clone())
    }

    /// Move toward newer commands, restoring the untouched draft at the end.
    pub fn newer(&mut self) -> Option<String> {
        let index = self.index?;
        if index == 0 {
            self.index = None;
            return self.draft.clone();
        }
        let next = index - 1;
        self.index = Some(next);
        self.matches.get(next).map(|entry| entry.command.clone())
    }

    /// End navigation after the user edits the line or submits a command.
    pub fn reset(&mut self) {
        self.matches.clear();
        self.index = None;
        self.draft = None;
        self.active_prefix = None;
    }

    pub fn is_active(&self) -> bool {
        self.index.is_some()
    }
}

#[cfg(test)]
mod tests {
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
}
