// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-completion/src/history_store.rs.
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
