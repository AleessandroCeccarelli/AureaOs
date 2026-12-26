// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! How a search query is interpreted: case, whole words, regular expression.

use regex::{Regex, RegexBuilder};

/// Search modes a find bar can toggle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SearchOptions {
    pub case_sensitive: bool,
    /// Matches must start and end on a word boundary.
    pub whole_word: bool,
    /// The query is a regular expression instead of literal text.
    pub regex: bool,
}

impl SearchOptions {
    /// Plain substring search takes the fast literal path.
    pub(crate) fn is_literal(self) -> bool {
        !self.whole_word && !self.regex
    }

    /// Compile the query for the pattern path; `None` when it is not a valid
    /// expression (the user is still typing it).
    pub(crate) fn compile(self, query: &str) -> Option<Regex> {
        let body = if self.regex {
            query.to_owned()
        } else {
            regex::escape(query)
        };
        let pattern = if self.whole_word {
            format!(r"\b(?:{body})\b")
        } else {
            body
        };
        RegexBuilder::new(&pattern)
            .case_insensitive(!self.case_sensitive)
            .size_limit(1 << 20)
            .build()
            .ok()
    }
}
