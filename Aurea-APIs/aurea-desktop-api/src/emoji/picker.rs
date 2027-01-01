// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli
//! Recent-first and category-filtered emoji picker ordering.

use super::{
    catalog::{EMOJI_CATALOG, EmojiEntry},
    search::search_emoji,
};

/// Builds the exact visible picker order: matching search results, or recent
/// emoji followed by the remaining catalog when the query is empty.
pub fn picker_entries(query: &str, recents: &[String]) -> Vec<&'static EmojiEntry> {
    picker_entries_for_category(query, "all", recents)
}

/// Returns the visible entries filtered by both query and stable category id.
pub fn picker_entries_for_category(
    query: &str,
    category: &str,
    recents: &[String],
) -> Vec<&'static EmojiEntry> {
    let matches_category = |entry: &&EmojiEntry| category == "all" || entry.category == category;
    if !query.trim().is_empty() {
        return search_emoji(query)
            .filter(matches_category)
            .take(12)
            .collect();
    }

    let mut entries: Vec<&'static EmojiEntry> = Vec::with_capacity(12);
    if category == "all" {
        for glyph in recents {
            if let Some(entry) = EMOJI_CATALOG.iter().find(|entry| entry.glyph == glyph)
                && !entries.iter().any(|existing| existing.glyph == entry.glyph)
            {
                entries.push(entry);
            }
            if entries.len() == 12 {
                return entries;
            }
        }
    }
    for entry in EMOJI_CATALOG.iter().filter(matches_category) {
        if !entries.iter().any(|existing| existing.glyph == entry.glyph) {
            entries.push(entry);
        }
        if entries.len() == 12 {
            break;
        }
    }
    entries
}
