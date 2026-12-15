// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-screen/src/scrollback.rs.
use super::*;
    use crate::{CellAttributes, CellWidth};

    fn line(value: &str) -> Vec<Cell> {
        value
            .chars()
            .map(|character| Cell {
                text: character.to_string(),
                width: CellWidth::Single,
                attributes: CellAttributes::default(),
            })
            .collect()
    }

    #[test]
    fn retains_lines_in_oldest_first_order() {
        let mut scrollback = Scrollback::new(3);
        scrollback.push(line("one"));
        scrollback.push(line("two"));
        assert_eq!(scrollback.line(0).map(cells_to_text), Some("one".into()));
        assert_eq!(scrollback.to_text(), "one\ntwo");
    }

    #[test]
    fn evicts_only_the_oldest_line_at_capacity() {
        let mut scrollback = Scrollback::new(2);
        scrollback.push(line("one"));
        scrollback.push(line("two"));
        scrollback.push(line("three"));
        assert_eq!(scrollback.to_text(), "two\nthree");
        assert_eq!(scrollback.len(), 2);
    }

    #[test]
    fn byte_budget_evicts_oldest_complete_lines_and_reports_loss() {
        let sample = line("1234");
        let row_bytes = line_storage_bytes(&sample);
        let mut scrollback = Scrollback::with_limits(10, row_bytes * 2);
        scrollback.push(line("1111"));
        scrollback.push(line("2222"));
        scrollback.push(line("3333"));

        assert_eq!(scrollback.len(), 2);
        assert_eq!(scrollback.to_text(), "2222\n3333");
        assert!(scrollback.retained_bytes() <= scrollback.byte_budget());
        assert_eq!(scrollback.evicted_lines(), 1);
        assert!(scrollback.evicted_bytes() >= row_bytes as u64);
    }

    #[test]
    fn oversized_line_is_rejected_whole_and_never_partially_truncated() {
        let mut scrollback = Scrollback::with_limits(10, 1);
        scrollback.push(line("complete row"));
        assert!(scrollback.is_empty());
        assert_eq!(scrollback.evicted_lines(), 1);
        assert_eq!(scrollback.to_text(), "");
    }

    #[test]
    fn clear_releases_retained_budget_without_erasing_eviction_history() {
        let mut scrollback = Scrollback::with_limits(2, 4096);
        scrollback.push(line("one"));
        scrollback.clear();
        assert_eq!(scrollback.retained_bytes(), 0);
        assert_eq!(scrollback.evicted_lines(), 0);
        assert!(scrollback.is_empty());
    }

    #[test]
    fn zero_capacity_retains_nothing() {
        let mut scrollback = Scrollback::new(0);
        scrollback.push(line("discarded"));
        assert!(scrollback.is_empty());
        assert_eq!(scrollback.to_text(), "");
    }
