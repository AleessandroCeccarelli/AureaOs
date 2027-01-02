// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — File Chooser Client
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::ChooserError;

const MAX_TITLE: usize = 256;
const MAX_FILTERS: usize = 32;
const MAX_PATTERNS: usize = 64;

/// One line of the chooser's "file type" list, e.g. "Documents" with
/// `*.pdf` and `*.docx`. Patterns are globs; letter case is ignored by
/// giving both cases, so `*.pdf` should be listed as `*.pdf` and `*.PDF`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    pub name: String,
    pub patterns: Vec<String>,
}

/// What an application asks the user to pick: one file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OpenRequest {
    /// The chooser's title, already in the user's language.
    pub title: String,
    pub filters: Vec<Filter>,
}

impl OpenRequest {
    pub(crate) fn validate(&self) -> Result<(), ChooserError> {
        let clean = |text: &str| !text.contains('\0');
        let valid = self.title.len() <= MAX_TITLE
            && clean(&self.title)
            && self.filters.len() <= MAX_FILTERS
            && self.filters.iter().all(|filter| {
                clean(&filter.name)
                    && !filter.patterns.is_empty()
                    && filter.patterns.len() <= MAX_PATTERNS
                    && filter
                        .patterns
                        .iter()
                        .all(|pattern| !pattern.is_empty() && clean(pattern))
            });
        if valid {
            Ok(())
        } else {
            Err(ChooserError::InvalidRequest)
        }
    }
}
