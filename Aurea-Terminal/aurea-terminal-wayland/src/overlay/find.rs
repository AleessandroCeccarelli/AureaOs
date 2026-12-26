// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal overlays
// Copyright (C) 2026 Alessandro Ceccarelli

//! Find bar state: query text and the results computed by the screen model.

use aurea_terminal_screen::{SearchMatch, SearchOptions, SearchResults};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FindState {
    query: String,
    options: SearchOptions,
    results: Option<SearchResults>,
}

impl FindState {
    /// A find bar that reopens with the previous query and modes.
    pub fn with(query: String, options: SearchOptions) -> Self {
        Self {
            query,
            options,
            results: None,
        }
    }

    pub fn options(&self) -> SearchOptions {
        self.options
    }

    pub fn toggle_case(&mut self) {
        self.options.case_sensitive = !self.options.case_sensitive;
    }

    pub fn toggle_whole_word(&mut self) {
        self.options.whole_word = !self.options.whole_word;
    }

    pub fn toggle_regex(&mut self) {
        self.options.regex = !self.options.regex;
    }

    /// The query is a regular expression that does not compile.
    pub fn is_invalid_pattern(&self) -> bool {
        self.results
            .as_ref()
            .is_some_and(SearchResults::is_invalid_pattern)
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn push_text(&mut self, text: &str) {
        self.query.push_str(text);
    }

    pub fn backspace(&mut self) {
        self.query.pop();
    }

    pub fn set_results(&mut self, results: Option<SearchResults>) {
        self.results = results;
    }

    pub fn results(&self) -> Option<&SearchResults> {
        self.results.as_ref()
    }

    pub fn next_match(&mut self) -> Option<SearchMatch> {
        self.results.as_mut()?.next_match().copied()
    }

    pub fn previous_match(&mut self) -> Option<SearchMatch> {
        self.results.as_mut()?.previous_match().copied()
    }

    pub fn current(&self) -> Option<SearchMatch> {
        self.results.as_ref()?.current().copied()
    }

    /// "3/17", "0/0" or empty while nothing is typed.
    pub fn counter(&self) -> String {
        if self.query.is_empty() {
            return String::new();
        }
        match &self.results {
            Some(results) => format!(
                "{}/{}",
                results.current_index().map_or(0, |index| index + 1),
                results.matches().len()
            ),
            None => "0/0".to_owned(),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/overlay_find_tests.rs"]
mod tests;
