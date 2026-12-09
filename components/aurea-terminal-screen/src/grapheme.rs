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
mod tests {
    use super::*;

    #[test]
    fn recognizes_unicode_grapheme_extensions() {
        for (base, extension) in [
            ("👍", '🏽'),
            ("✈", '️'),
            ("1", '⃣'),
            ("🇮", '🇹'),
            ("👨‍👩‍", '👧'),
        ] {
            assert!(extends_previous_grapheme(base, extension), "{base:?} + {extension:?}");
        }
    }

    #[test]
    fn does_not_join_independent_characters() {
        assert!(!extends_previous_grapheme("A", 'B'));
        assert!(!extends_previous_grapheme("界", '語'));
    }

    #[test]
    fn rejects_a_cell_with_multiple_graphemes() {
        assert!(!extends_previous_grapheme("ab", 'c'));
    }
}
