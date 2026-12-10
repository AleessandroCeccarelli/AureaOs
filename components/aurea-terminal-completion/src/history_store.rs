// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded, memory-only command history owned by one terminal session.
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard},
};
const DEFAULT_MAX_ENTRIES: usize = 2_000;
const DEFAULT_MAX_COMMAND_BYTES: usize = 8 * 1024;
const HARD_MAX_ENTRIES: usize = 50_000;
const HARD_MAX_COMMAND_BYTES: usize = 64 * 1024;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordOutcome {
    Recorded,
    Empty,
    Sensitive,
    TooLong,
    ContainsControlCharacters,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HistoryEntry {
    pub sequence: u64,
    pub command: String,
}
#[derive(Debug)]
struct HistoryState {
    entries: VecDeque<HistoryEntry>,
    next_sequence: u64,
    max_entries: usize,
    max_command_bytes: usize,
}
/// Create one store per terminal tab. Clones share only that tab's history.
#[derive(Clone, Debug)]
pub struct SessionHistory {
    state: Arc<Mutex<HistoryState>>,
}
impl Default for SessionHistory {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_ENTRIES, DEFAULT_MAX_COMMAND_BYTES)
    }
}
impl SessionHistory {
    pub fn new(max_entries: usize, max_command_bytes: usize) -> Self {
        Self {
            state: Arc::new(Mutex::new(HistoryState {
                entries: VecDeque::new(),
                next_sequence: 1,
                max_entries: max_entries.clamp(1, HARD_MAX_ENTRIES),
                max_command_bytes: max_command_bytes.clamp(1, HARD_MAX_COMMAND_BYTES),
            })),
        }
    }
    fn lock(&self) -> MutexGuard<'_, HistoryState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
    /// Call only after a user submits a command; never for generated suggestions.
    pub fn record_submitted(&self, command: &str) -> RecordOutcome {
        let command = command.trim();
        if command.is_empty() {
            return RecordOutcome::Empty;
        }
        if command.chars().any(char::is_control) {
            return RecordOutcome::ContainsControlCharacters;
        }
        if looks_sensitive(command) {
            return RecordOutcome::Sensitive;
        }
        let mut s = self.lock();
        if command.len() > s.max_command_bytes {
            return RecordOutcome::TooLong;
        }
        let sequence = s.next_sequence;
        s.next_sequence = s.next_sequence.saturating_add(1);
        s.entries.push_back(HistoryEntry {
            sequence,
            command: command.to_owned(),
        });
        while s.entries.len() > s.max_entries {
            s.entries.pop_front();
        }
        RecordOutcome::Recorded
    }
    pub fn matching_prefix(&self, prefix: &str, limit: usize) -> Vec<HistoryEntry> {
        if prefix.is_empty() || limit == 0 {
            return Vec::new();
        }
        let p = prefix.to_lowercase();
        self.lock()
            .entries
            .iter()
            .rev()
            .filter(|e| e.command.to_lowercase().starts_with(&p))
            .take(limit)
            .cloned()
            .collect()
    }
    pub fn search(&self, query: &str, limit: usize) -> Vec<HistoryEntry> {
        if query.trim().is_empty() || limit == 0 {
            return Vec::new();
        }
        let q = query.to_lowercase();
        self.lock()
            .entries
            .iter()
            .rev()
            .filter(|e| e.command.to_lowercase().contains(&q))
            .take(limit)
            .cloned()
            .collect()
    }
    /// Return the newest entries first, for unfiltered Up-arrow navigation.
    pub fn latest(&self, limit: usize) -> Vec<HistoryEntry> {
        if limit == 0 {
            return Vec::new();
        }
        self.lock()
            .entries
            .iter()
            .rev()
            .take(limit)
            .cloned()
            .collect()
    }
    pub fn clear(&self) {
        self.lock().entries.clear();
    }
    pub fn set_limits(&self, max_entries: usize, max_command_bytes: usize) {
        let mut s = self.lock();
        s.max_entries = max_entries.clamp(1, HARD_MAX_ENTRIES);
        s.max_command_bytes = max_command_bytes.clamp(1, HARD_MAX_COMMAND_BYTES);
        let max = s.max_command_bytes;
        s.entries.retain(|entry| entry.command.len() <= max);
        while s.entries.len() > s.max_entries {
            s.entries.pop_front();
        }
    }
    pub fn len(&self) -> usize {
        self.lock().entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
/// Conservative heuristic: reject the whole command, rather than partially redact.
/// This is defense in depth, not a complete secret detector.
fn looks_sensitive(command: &str) -> bool {
    let lower = command.to_ascii_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    const ASSIGN: &[&str] = &[
        "password=",
        "passwd=",
        "token=",
        "access_token=",
        "refresh_token=",
        "api_key=",
        "apikey=",
        "secret=",
        "client_secret=",
        "authorization=",
        "private_key=",
        "credential=",
    ];
    if words.iter().any(|w| {
        ASSIGN.iter().any(|m| w.contains(m))
            || w.starts_with("bearer:")
            || w.starts_with("bearer=")
            || (w.contains("://") && w.contains('@'))
    }) {
        return true;
    }
    const FLAGS: &[&str] = &[
        "--password",
        "--passwd",
        "--token",
        "--access-token",
        "--api-key",
        "--secret",
        "--client-secret",
        "--authorization",
        "--credential",
        "-password",
        "-token",
    ];
    words.iter().enumerate().any(|(i, w)| {
        FLAGS
            .iter()
            .any(|f| *w == *f || w.strip_prefix(f).is_some_and(|s| s.starts_with('=')))
            && (w.contains('=') || i + 1 < words.len())
    }) || lower.contains("authorization: bearer ")
        || lower.starts_with("sshpass ")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_newest_first() {
        let h = SessionHistory::new(2, 128);
        h.record_submitted("echo one");
        h.record_submitted("echo two");
        h.record_submitted("echo three");
        let m = h.matching_prefix("echo", 10);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].command, "echo three");
        assert_eq!(m[1].command, "echo two");
    }
    #[test]
    fn clone_shares_but_new_session_isolated() {
        let a = SessionHistory::default();
        let b = a.clone();
        let c = SessionHistory::default();
        a.record_submitted("cargo check");
        assert_eq!(b.len(), 1);
        assert!(c.is_empty());
    }
    #[test]
    fn rejects_common_secret_patterns() {
        let h = SessionHistory::default();
        for c in [
            "API_TOKEN=abc tool",
            "curl --password hunter2 https://example.test",
            "sshpass -p hunter2 ssh host",
            "curl https://user:pass@example.test",
            "curl -H 'Authorization: Bearer abc' https://example.test",
        ] {
            assert_eq!(h.record_submitted(c), RecordOutcome::Sensitive, "{}", c);
        }
        assert!(h.is_empty());
    }
    #[test]
    fn case_insensitive_search() {
        let h = SessionHistory::default();
        h.record_submitted("Cargo check");
        h.record_submitted("cargo test");
        assert_eq!(h.search("ARGO", 10).len(), 2);
        assert_eq!(h.matching_prefix("CARGO T", 10)[0].command, "cargo test");
    }
    #[test]
    fn limit_change_evicts() {
        let h = SessionHistory::default();
        h.record_submitted("echo short");
        h.record_submitted("echo a much longer command");
        h.set_limits(1, 12);
        assert_eq!(h.len(), 1);
        assert_eq!(h.matching_prefix("echo", 1)[0].command, "echo short");
    }
    #[test]
    fn rejects_empty_controls_and_oversize() {
        let h = SessionHistory::new(10, 4);
        assert_eq!(h.record_submitted("  "), RecordOutcome::Empty);
        assert_eq!(
            h.record_submitted("echo\nhi"),
            RecordOutcome::ContainsControlCharacters
        );
        assert_eq!(h.record_submitted("12345"), RecordOutcome::TooLong);
        assert!(h.is_empty());
    }
}
