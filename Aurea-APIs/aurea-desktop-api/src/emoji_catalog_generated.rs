// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli
//
// Bootstrap catalog seed. Replace this file with the deterministic output of
// tools/emoji/generate_catalog.py after official Unicode/CLDR data is reviewed.
pub const EMOJI_CATALOG: &[EmojiEntry] = &[
    EmojiEntry { glyph: "😀", category: "smileys-emotion", keywords: &["grinning", "smile", "happy", "face"] },
    EmojiEntry { glyph: "😂", category: "smileys-emotion", keywords: &["joy", "laugh", "tears", "funny"] },
    EmojiEntry { glyph: "🥰", category: "smileys-emotion", keywords: &["love", "hearts", "affection", "smiling"] },
    EmojiEntry { glyph: "😎", category: "smileys-emotion", keywords: &["cool", "sunglasses", "confident"] },
    EmojiEntry { glyph: "🤔", category: "smileys-emotion", keywords: &["thinking", "wonder", "question"] },
    EmojiEntry { glyph: "😭", category: "smileys-emotion", keywords: &["cry", "sad", "tears", "sob"] },
    EmojiEntry { glyph: "👍", category: "people-body", keywords: &["thumbs up", "like", "approve", "yes"] },
    EmojiEntry { glyph: "🙌", category: "people-body", keywords: &["raised hands", "celebrate", "hooray"] },
    EmojiEntry { glyph: "❤️", category: "symbols", keywords: &["heart", "love", "red heart"] },
    EmojiEntry { glyph: "🎉", category: "activities", keywords: &["party", "celebration", "confetti"] },
    EmojiEntry { glyph: "🔥", category: "animals-nature", keywords: &["fire", "flame", "hot", "lit"] },
    EmojiEntry { glyph: "🚀", category: "travel-places", keywords: &["rocket", "space", "launch"] },
    EmojiEntry { glyph: "🐱", category: "animals-nature", keywords: &["cat", "pet", "kitty"] },
    EmojiEntry { glyph: "🐶", category: "animals-nature", keywords: &["dog", "pet", "puppy"] },
    EmojiEntry { glyph: "🍕", category: "food-drink", keywords: &["pizza", "food", "italian"] },
    EmojiEntry { glyph: "🍝", category: "food-drink", keywords: &["pasta", "food", "italian", "spaghetti"] },
    EmojiEntry { glyph: "☕", category: "food-drink", keywords: &["coffee", "drink", "cafe"] },
    EmojiEntry { glyph: "🌍", category: "travel-places", keywords: &["earth", "world", "globe", "travel"] },
    EmojiEntry { glyph: "⚽", category: "activities", keywords: &["football", "soccer", "sport"] },
    EmojiEntry { glyph: "🎵", category: "activities", keywords: &["music", "note", "song"] },
    EmojiEntry { glyph: "✨", category: "symbols", keywords: &["sparkles", "magic", "shine"] },
    EmojiEntry { glyph: "💻", category: "objects", keywords: &["laptop", "computer", "technology"] },
    EmojiEntry { glyph: "📱", category: "objects", keywords: &["mobile", "phone", "technology"] },
    EmojiEntry { glyph: "🇮🇹", category: "flags", keywords: &["flag", "italy", "italian"] },
    EmojiEntry { glyph: "🇺🇸", category: "flags", keywords: &["flag", "united states", "usa"] },
];


pub const EMOJI_VARIANTS: &[EmojiVariant] = &[];
