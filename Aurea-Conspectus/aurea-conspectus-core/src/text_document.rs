// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::DocumentError;

/// Largest text file Conspectus opens (16 MiB).
pub const MAX_TEXT_BYTES: usize = 16 * 1024 * 1024;

/// A plain-text document, split into lines.
///
/// UTF-8 (with or without a byte-order mark) is read as is; other bytes are
/// read as Latin-1 so an old file still opens instead of failing. Every line
/// ending (`\n`, `\r\n`, `\r`) becomes one line break.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextDocument {
    lines: Vec<String>,
    was_utf8: bool,
}

impl TextDocument {
    pub fn open(bytes: &[u8]) -> Result<Self, DocumentError> {
        if bytes.is_empty() {
            return Err(DocumentError::Empty);
        }
        if bytes.len() > MAX_TEXT_BYTES {
            return Err(DocumentError::TooLarge);
        }
        if bytes.contains(&0) {
            return Err(DocumentError::Unsupported);
        }
        let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        let (text, was_utf8) = match std::str::from_utf8(bytes) {
            Ok(text) => (text.to_owned(), true),
            Err(_) => (bytes.iter().map(|byte| char::from(*byte)).collect(), false),
        };
        Ok(Self {
            lines: split_lines(&text),
            was_utf8,
        })
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// False when the bytes were not valid UTF-8 and were read as Latin-1.
    pub fn was_utf8(&self) -> bool {
        self.was_utf8
    }
}

fn split_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                lines.push(std::mem::take(&mut current));
            }
            '\n' => lines.push(std::mem::take(&mut current)),
            other => current.push(other),
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}
