// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Unicode grapheme-boundary helpers for incremental terminal input.

use unicode_segmentation::UnicodeSegmentation;

/// Returns whether appending a character keeps the previous cell as one
/// extended grapheme cluster.
pub(crate) fn extends_previous_grapheme(previous: &str, character: char) -> bool {
    if previous.is_empty() || previous.graphemes(true).count() != 1 {
        return false;
    }
    let mut candidate = String::with_capacity(previous.len() + character.len_utf8());
    candidate.push_str(previous);
    candidate.push(character);
    candidate.graphemes(true).count() == 1
}

#[cfg(test)]
#[path = "../tests/unit/grapheme_tests.rs"]
mod tests;
