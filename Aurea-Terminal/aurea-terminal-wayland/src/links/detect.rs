// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal links
// Copyright (C) 2026 Alessandro Ceccarelli

//! Finds web and file URLs in one row of terminal cells.

use aurea_terminal_screen::Cell;

const SCHEMES: [&str; 4] = ["https://", "http://", "file://", "mailto:"];

/// A URL and the cell columns it covers (`end` exclusive).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkSpan {
    pub start: usize,
    pub end: usize,
    pub url: String,
}

fn is_url_char(character: char) -> bool {
    !character.is_whitespace() && !character.is_control() && !"<>\"'`{}|\\^".contains(character)
}

/// Punctuation that usually ends a sentence rather than a URL.
fn is_trailing(character: char) -> bool {
    matches!(character, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']')
}

/// Text of the row with the column of each character.
fn row_chars(cells: &[Cell]) -> Vec<(char, usize)> {
    let mut chars = Vec::new();
    for (column, cell) in cells.iter().enumerate() {
        if cell.text.is_empty() {
            continue;
        }
        for character in cell.text.chars() {
            chars.push((character, column));
        }
    }
    chars
}

/// The URL under `column`, if any.
pub fn link_at(cells: &[Cell], column: usize) -> Option<LinkSpan> {
    let chars = row_chars(cells);
    let text: Vec<char> = chars.iter().map(|&(character, _)| character).collect();
    let mut index = 0;
    while index < text.len() {
        let rest: String = text[index..].iter().collect();
        let Some(scheme) = SCHEMES.iter().find(|scheme| rest.starts_with(*scheme)) else {
            index += 1;
            continue;
        };
        let mut end = index;
        while end < text.len() && is_url_char(text[end]) {
            end += 1;
        }
        while end > index + scheme.chars().count() && is_trailing(text[end - 1]) {
            // Keep a closing bracket that matches an opening one inside the URL.
            if text[end - 1] == ')' && text[index..end].contains(&'(') {
                break;
            }
            end -= 1;
        }
        if end > index + scheme.chars().count() {
            let (start_col, end_col) = (chars[index].1, chars[end - 1].1 + 1);
            if (start_col..end_col).contains(&column) {
                return Some(LinkSpan {
                    start: start_col,
                    end: end_col,
                    url: text[index..end].iter().collect(),
                });
            }
        }
        index = end.max(index + 1);
    }
    None
}

#[cfg(test)]
#[path = "../../tests/unit/links_detect_tests.rs"]
mod tests;
