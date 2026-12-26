// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-independent incremental search over retained terminal cells.

use crate::{Cell, CellWidth, SearchOptions, TerminalScreen};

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
    invalid_pattern: bool,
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
    /// The query is a regular expression that does not compile (yet).
    pub fn is_invalid_pattern(&self) -> bool {
        self.invalid_pattern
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
        self.search_with(
            query,
            SearchOptions {
                case_sensitive,
                ..SearchOptions::default()
            },
        )
    }

    /// Like [`Self::search`], with whole-word and regular-expression modes.
    /// Pattern matches never span lines and empty matches are ignored.
    pub fn search_with(&self, query: &str, options: SearchOptions) -> SearchResults {
        let mut results = SearchResults {
            query: query.to_owned(),
            matches: Vec::new(),
            current: None,
            invalid_pattern: false,
        };
        if query.is_empty() {
            return results;
        }
        if !options.is_literal() {
            let Some(pattern) = options.compile(query) else {
                results.invalid_pattern = true;
                return results;
            };
            for (row, cells) in self
                .scrollback()
                .iter()
                .chain(self.cells().chunks(self.columns()))
                .enumerate()
            {
                let (line, byte_to_column) = normalized_line(cells, true);
                for found in pattern.find_iter(&line).filter(|found| !found.is_empty()) {
                    if let (Some(&start_column), Some(&end_column)) = (
                        byte_to_column.get(found.start()),
                        byte_to_column.get(found.end() - 1),
                    ) {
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
            return results;
        }
        let case_sensitive = options.case_sensitive;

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
#[path = "../tests/unit/search_tests.rs"]
mod tests;
