// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal links
// Copyright (C) 2026 Alessandro Ceccarelli

//! Finds web and file URLs in one row of terminal cells.

use aurea_terminal_screen::{Cell, CellWidth};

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

/// The OSC 8 target of the cell at `column`; the second half of a wide
/// character belongs to the cell before it.
fn osc8_target(cells: &[Cell], column: usize) -> Option<&str> {
    let cell = cells.get(column)?;
    if cell.width == CellWidth::Continuation {
        return cells.get(column.checked_sub(1)?)?.link.as_deref();
    }
    cell.link.as_deref()
}

/// The explicit OSC 8 link under `column`: the run of neighbouring cells
/// that share the same target.
fn osc8_link_at(cells: &[Cell], column: usize) -> Option<LinkSpan> {
    let target = osc8_target(cells, column)?;
    let mut start = column;
    while start > 0 && osc8_target(cells, start - 1) == Some(target) {
        start -= 1;
    }
    let mut end = column + 1;
    while end < cells.len() && osc8_target(cells, end) == Some(target) {
        end += 1;
    }
    Some(LinkSpan {
        start,
        end,
        url: target.to_owned(),
    })
}

/// The link under `column`, if any. A link the application declared with
/// OSC 8 wins over one guessed from the visible text.
pub fn link_at(cells: &[Cell], column: usize) -> Option<LinkSpan> {
    osc8_link_at(cells, column).or_else(|| guessed_link_at(cells, column))
}

/// The URL under `column` found by reading the row's text.
fn guessed_link_at(cells: &[Cell], column: usize) -> Option<LinkSpan> {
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
