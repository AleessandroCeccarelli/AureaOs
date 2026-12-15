// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-screen/src/grapheme.rs.
use super::*;

    #[test]
    fn recognizes_unicode_grapheme_extensions() {
        for (base, extension) in [("👍", '🏽'), ("✈", '️'), ("1", '⃣'), ("🇮", '🇹'), ("👨‍👩‍", '👧')]
        {
            assert!(
                extends_previous_grapheme(base, extension),
                "{base:?} + {extension:?}"
            );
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
