// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-independent incremental search over retained terminal cells.

use crate::{Cell, CellWidth, TerminalScreen};

/// A cell coordinate in the combined terminal history.
///
/// Rows are zero-based and oldest-first: retained scrollback comes first,
/// followed by visible rows. Columns are zero-based terminal columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchPoint {
    pub row: usize,
    pub column: usize,
}

/// Inclusive cell range for one text match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchMatch {
    pub start: SearchPoint,
    pub end: SearchPoint,
}

/// Search matches for one query. Rebuild on every query edit for incremental search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResults {
    query: String,
    matches: Vec<SearchMatch>,
    current: Option<usize>,
}

impl SearchResults {
    pub fn query(&self) -> &str {
        &self.query
    }
    pub fn matches(&self) -> &[SearchMatch] {
        &self.matches
    }
    pub fn current(&self) -> Option<&SearchMatch> {
        self.current.and_then(|index| self.matches.get(index))
    }
    pub fn current_index(&self) -> Option<usize> {
        self.current
    }
    pub fn is_empty(&self) -> bool {
        self.matches.is_empty()
    }

    /// Advance to the next match, wrapping from the last to the first.
    pub fn next_match(&mut self) -> Option<&SearchMatch> {
        if self.matches.is_empty() {
            return None;
        }
        self.current = Some(
            self.current
                .map_or(0, |index| (index + 1) % self.matches.len()),
        );
        self.current()
    }

    /// Move to the previous match, wrapping from the first to the last.
    pub fn previous_match(&mut self) -> Option<&SearchMatch> {
        if self.matches.is_empty() {
            return None;
        }
        self.current = Some(self.current.map_or(self.matches.len() - 1, |index| {
            if index == 0 {
                self.matches.len() - 1
            } else {
                index - 1
            }
        }));
        self.current()
    }
}

impl TerminalScreen {
    /// Find occurrences in retained scrollback and visible rows.
    ///
    /// Matching is line-local and never crosses a line break. Case-insensitive
    /// mode uses Unicode lowercase expansion and maps matches back to cells.
    pub fn search(&self, query: &str, case_sensitive: bool) -> SearchResults {
        let mut results = SearchResults {
            query: query.to_owned(),
            matches: Vec::new(),
            current: None,
        };
        if query.is_empty() {
            return results;
        }

        let needle = if case_sensitive {
            query.to_owned()
        } else {
            query.chars().flat_map(char::to_lowercase).collect()
        };
        if needle.is_empty() {
            return results;
        }

        for (row, cells) in self
            .scrollback()
            .iter()
            .chain(self.cells().chunks(self.columns()))
            .enumerate()
        {
            let (line, byte_to_column) = normalized_line(cells, case_sensitive);
            if needle.len() > line.len() {
                continue;
            }

            // Start at every UTF-8 character boundary so overlapping matches
            // (for example, `ana` in `banana`) are retained.
            for (offset, _) in line
                .char_indices()
                .filter(|(offset, _)| line[*offset..].starts_with(&needle))
            {
                let end_offset = offset + needle.len() - 1;
                if let (Some(&start_column), Some(&end_column)) =
                    (byte_to_column.get(offset), byte_to_column.get(end_offset))
                {
                    results.matches.push(SearchMatch {
                        start: SearchPoint {
                            row,
                            column: start_column,
                        },
                        end: SearchPoint {
                            row,
                            column: end_column,
                        },
                    });
                }
            }
        }
        if !results.matches.is_empty() {
            results.current = Some(0);
        }
        results
    }
}

fn normalized_line(cells: &[Cell], case_sensitive: bool) -> (String, Vec<usize>) {
    let mut output = String::new();
    let mut mapping = Vec::new();
    for (column, cell) in cells.iter().enumerate() {
        if cell.width == CellWidth::Continuation {
            continue;
        }
        let transformed: String = if case_sensitive {
            cell.text.clone()
        } else {
            cell.text.chars().flat_map(char::to_lowercase).collect()
        };
        output.push_str(&transformed);
        mapping.extend(std::iter::repeat_n(column, transformed.len()));
    }
    (output, mapping)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_terminal_vt::VtAction;

    fn screen_with_text(rows: usize, columns: usize, history: usize, text: &str) -> TerminalScreen {
        let mut screen = TerminalScreen::new(rows, columns, history).unwrap();
        for character in text.chars() {
            if character == '\n' {
                screen.apply(&VtAction::Execute(0x0A));
                screen.apply(&VtAction::Execute(0x0D));
            } else {
                screen.apply(&VtAction::Print(character));
            }
        }
        screen
    }

    #[test]
    fn searches_scrollback_and_visible_rows_oldest_first() {
        let screen = screen_with_text(2, 8, 4, "needle\nother\nneedle");
        let results = screen.search("needle", true);
        assert_eq!(results.matches().len(), 2);
        assert_eq!(
            results.matches()[0].start,
            SearchPoint { row: 0, column: 0 }
        );
        assert_eq!(
            results.matches()[1].start,
            SearchPoint { row: 2, column: 0 }
        );
    }

    #[test]
    fn case_sensitivity_is_configurable() {
        let screen = screen_with_text(1, 16, 0, "AureaOS aureaos");
        assert_eq!(screen.search("aureaos", true).matches().len(), 1);
        assert_eq!(screen.search("aureaos", false).matches().len(), 2);
    }

    #[test]
    fn maps_wide_grapheme_match_to_terminal_cells() {
        let screen = screen_with_text(1, 8, 0, "界x");
        let found = screen.search("界x", true);
        assert_eq!(found.matches()[0].start.column, 0);
        assert_eq!(found.matches()[0].end.column, 2);
    }

    #[test]
    fn overlapping_matches_are_preserved() {
        let screen = screen_with_text(1, 16, 0, "banana");
        let found = screen.search("ana", true);
        assert_eq!(found.matches().len(), 2);
        assert_eq!(found.matches()[0].start.column, 1);
        assert_eq!(found.matches()[1].start.column, 3);
    }

    #[test]
    fn first_match_is_selected_immediately() {
        let screen = screen_with_text(1, 16, 0, "x x");
        let found = screen.search("x", true);
        assert_eq!(found.current_index(), Some(0));
        assert_eq!(found.current().unwrap().start.column, 0);
    }

    #[test]
    fn navigation_wraps_in_both_directions() {
        let screen = screen_with_text(1, 16, 0, "x x x");
        let mut found = screen.search("x", true);
        assert_eq!(found.current().unwrap().start.column, 0);
        assert_eq!(found.next_match().unwrap().start.column, 2);
        assert_eq!(found.next_match().unwrap().start.column, 4);
        assert_eq!(found.next_match().unwrap().start.column, 0);
        assert_eq!(found.previous_match().unwrap().start.column, 4);
    }

    #[test]
    fn empty_query_and_no_match_are_safe() {
        let screen = screen_with_text(1, 8, 0, "AureaOS");
        assert!(screen.search("", true).is_empty());
        let mut missing = screen.search("missing", false);
        assert!(missing.next_match().is_none());
        assert!(missing.previous_match().is_none());
    }

    #[test]
    fn does_not_match_across_line_boundaries() {
        let screen = screen_with_text(2, 8, 0, "abc\ndef");
        assert!(screen.search("cde", true).is_empty());
    }
}
