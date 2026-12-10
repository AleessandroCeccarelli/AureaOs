// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

/// Semantic category used by the presentation layer for icons and grouping.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum CompletionKind {
    Command,
    Subcommand,
    Option,
    Argument,
    File,
    Directory,
    History,
    Explanation,
    AiSuggestion,
}

/// How a selected candidate changes the editable command line.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InsertMode {
    /// Replace the range from `replace_start` to the cursor.
    ReplacePrefix,
    /// Append the candidate's insertion text at the cursor.
    Append,
    /// Replace the complete current token.
    ReplaceToken,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompletionCandidate {
    pub display: String,
    pub insert: String,
    pub description: Option<String>,
    pub kind: CompletionKind,
    pub score: i32,
    pub replace_start: usize,
    pub insert_mode: InsertMode,
    /// Stable provider-local identity, useful for UI selection preservation.
    pub identity: Option<String>,
}

impl CompletionCandidate {
    pub fn new(
        display: impl Into<String>,
        insert: impl Into<String>,
        kind: CompletionKind,
    ) -> Self {
        Self {
            display: display.into(),
            insert: insert.into(),
            description: None,
            kind,
            score: 0,
            replace_start: 0,
            insert_mode: InsertMode::ReplacePrefix,
            identity: None,
        }
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn with_score(mut self, score: i32) -> Self {
        self.score = score;
        self
    }
}

impl fmt::Display for CompletionCandidate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display)
    }
}
