// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared, renderer-independent emoji metadata for AureaOS input surfaces.

/// A searchable emoji entry shared by the Shell and compositor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmojiEntry {
    /// Unicode grapheme inserted into the active text input.
    pub glyph: &'static str,
    /// Stable category identifier used by the picker.
    pub category: &'static str,
    /// Lowercase search terms, including common names and synonyms.
    pub keywords: &'static [&'static str],
}

/// A stable picker category and its localized-ready display label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmojiCategory {
    pub id: &'static str,
    pub label: &'static str,
}

/// Stable category order used by keyboard navigation and the picker.
pub const EMOJI_CATEGORIES: &[EmojiCategory] = &[
    EmojiCategory { id: "all", label: "All" },
    EmojiCategory { id: "smileys", label: "Smileys" },
    EmojiCategory { id: "people", label: "People" },
    EmojiCategory { id: "animals", label: "Animals" },
    EmojiCategory { id: "food", label: "Food" },
    EmojiCategory { id: "travel", label: "Travel" },
    EmojiCategory { id: "activities", label: "Activities" },
    EmojiCategory { id: "symbols", label: "Symbols" },
];

/// Initial curated emoji set. Keep this metadata independent of artwork and
/// presentation so search, accessibility labels and pointer selection share
/// one authoritative catalog.
pub const EMOJI_CATALOG: &[EmojiEntry] = &[
    EmojiEntry { glyph: "😀", category: "smileys", keywords: &["grinning", "smile", "happy", "face"] },
    EmojiEntry { glyph: "😂", category: "smileys", keywords: &["joy", "laugh", "tears", "funny"] },
    EmojiEntry { glyph: "🥰", category: "smileys", keywords: &["love", "hearts", "affection", "smiling"] },
    EmojiEntry { glyph: "😎", category: "smileys", keywords: &["cool", "sunglasses", "confident"] },
    EmojiEntry { glyph: "🤔", category: "smileys", keywords: &["thinking", "wonder", "question"] },
    EmojiEntry { glyph: "😭", category: "smileys", keywords: &["cry", "sad", "tears", "sob"] },
    EmojiEntry { glyph: "👍", category: "people", keywords: &["thumbs up", "like", "approve", "yes"] },
    EmojiEntry { glyph: "🙌", category: "people", keywords: &["raised hands", "celebrate", "hooray"] },
    EmojiEntry { glyph: "❤️", category: "symbols", keywords: &["heart", "love", "red heart"] },
    EmojiEntry { glyph: "🎉", category: "activities", keywords: &["party", "celebration", "confetti"] },
    EmojiEntry { glyph: "🔥", category: "nature", keywords: &["fire", "flame", "hot", "lit"] },
    EmojiEntry { glyph: "🚀", category: "travel", keywords: &["rocket", "space", "launch"] },
    EmojiEntry { glyph: "🐱", category: "animals", keywords: &["cat", "pet", "kitty"] },
    EmojiEntry { glyph: "🐶", category: "animals", keywords: &["dog", "pet", "puppy"] },
    EmojiEntry { glyph: "🍕", category: "food", keywords: &["pizza", "food", "italian"] },
    EmojiEntry { glyph: "🍝", category: "food", keywords: &["pasta", "food", "italian", "spaghetti"] },
    EmojiEntry { glyph: "☕", category: "food", keywords: &["coffee", "drink", "cafe"] },
    EmojiEntry { glyph: "🌍", category: "travel", keywords: &["earth", "world", "globe", "travel"] },
    EmojiEntry { glyph: "⚽", category: "activities", keywords: &["football", "soccer", "sport"] },
    EmojiEntry { glyph: "🎵", category: "activities", keywords: &["music", "note", "song"] },
    EmojiEntry { glyph: "✨", category: "symbols", keywords: &["sparkles", "magic", "shine"] },
];

/// Returns catalog entries matching a query without allocating or changing
/// the user's query. Empty/whitespace-only queries return the full catalog.
pub fn search_emoji(query: &str) -> impl Iterator<Item = &'static EmojiEntry> + '_ {
    let query = query.trim().to_lowercase();
    EMOJI_CATALOG.iter().filter(move |entry| {
        query.is_empty()
            || entry.glyph.contains(query.as_str())
            || entry.category.contains(query.as_str())
            || entry.keywords.iter().any(|keyword| keyword.contains(query.as_str()))
    })
}


/// Builds the exact visible picker order: matching search results, or recent
/// emoji followed by the remaining catalog when the query is empty.
pub fn picker_entries<'a>(
    query: &str,
    recents: &'a [String],
) -> Vec<&'static EmojiEntry> {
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
        return search_emoji(query).filter(matches_category).take(12).collect();
    }

    let mut entries: Vec<&'static EmojiEntry> = Vec::with_capacity(12);
    if category == "all" {
        for glyph in recents {
            if let Some(entry) = EMOJI_CATALOG.iter().find(|entry| entry.glyph == glyph) {
                if !entries.iter().any(|existing| existing.glyph == entry.glyph) {
                    entries.push(entry);
                }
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
