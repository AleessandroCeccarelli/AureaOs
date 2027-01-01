// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli
//! Unicode default emoji presentation and variation-selector policy.

use super::catalog::EMOJI_PRESENTATION_RANGES;

/// Returns whether a complete grapheme should use emoji presentation by default.
///
/// Explicit VS15 requests text presentation for the preceding scalar; VS16
/// requests emoji presentation. Otherwise the pinned Unicode Emoji_Presentation
/// property determines the default. The input grapheme is never modified.
pub fn prefers_emoji_presentation(grapheme: &str) -> bool {
    let mut characters = grapheme.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\u{FE0F}' => return true,
            '\u{FE0E}' => continue,
            _ => {}
        }
        let codepoint = character as u32;
        let has_emoji_presentation = EMOJI_PRESENTATION_RANGES
            .iter()
            .any(|(first, last)| (*first..=*last).contains(&codepoint));
        if has_emoji_presentation && characters.peek() != Some(&'\u{FE0E}') {
            return true;
        }
    }
    false
}
