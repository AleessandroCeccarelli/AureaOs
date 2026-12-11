// SPDX-License-Identifier: GPL-3.0-or-later

/// Cursor position is a UTF-8 byte offset into the command line.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CursorPosition(pub usize);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ShellContext {
    /// Executable name, e.g. bash, zsh or fish. Never inferred from user input.
    pub shell: Option<String>,
    pub working_directory: Option<String>,
    pub login_shell: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompletionRequest {
    pub line: String,
    pub cursor: CursorPosition,
    pub context: ShellContext,
    /// Whether this request was initiated explicitly (e.g. Tab).
    pub explicit: bool,
}

impl CompletionRequest {
    pub fn validate(&self) -> bool {
        self.line.is_char_boundary(self.cursor.0) && self.cursor.0 <= self.line.len()
    }

    pub fn prefix(&self) -> &str {
        self.line.get(..self.cursor.0).unwrap_or("")
    }
}
