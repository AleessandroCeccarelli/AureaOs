// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-completion/src/history_provider.rs.
use super::*;
    use crate::{CursorPosition, ShellContext};
    #[test]
    fn suggests_recent_matching_session_commands() {
        let h = SessionHistory::default();
        h.record_submitted("git status");
        h.record_submitted("git switch main");
        let p = HistoryCompletionProvider::new(h);
        let r = CompletionRequest {
            line: "git s".into(),
            cursor: CursorPosition(5),
            context: ShellContext::default(),
            explicit: true,
        };
        let c = p.complete(&r).unwrap();
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].insert, "git switch main");
        assert_eq!(c[0].kind, CompletionKind::History);
        assert_eq!(c[0].replace_start, 0);
    }
    #[test]
    fn cursor_in_middle_of_line_does_not_replace_trailing_text() {
        let h = SessionHistory::default();
        h.record_submitted("git status");
        let p = HistoryCompletionProvider::new(h);
        let r = CompletionRequest {
            line: "git s --short".into(),
            cursor: CursorPosition(5),
            context: ShellContext::default(),
            explicit: true,
        };
        assert!(p.complete(&r).unwrap().is_empty());
    }
    #[test]
    fn empty_prefix_returns_nothing() {
        let h = SessionHistory::default();
        h.record_submitted("git status");
        let p = HistoryCompletionProvider::new(h);
        let r = CompletionRequest {
            line: String::new(),
            cursor: CursorPosition(0),
            context: ShellContext::default(),
            explicit: true,
        };
        assert!(p.complete(&r).unwrap().is_empty());
    }
