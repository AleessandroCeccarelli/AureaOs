// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli
//! Shared, renderer-independent emoji metadata and picker services for AureaOS.

mod catalog;
mod categories;
mod manager;
mod picker;
mod presentation;
mod search;

pub use catalog::{
    EMOJI_CATALOG, EMOJI_PRESENTATION_RANGES, EMOJI_VARIANTS, EmojiEntry, EmojiSelection,
    EmojiVariant, EmojiVariantKind, emoji_variants,
};
pub use categories::{EMOJI_CATEGORIES, EmojiCategory, category_label};
pub use manager::EmojiCatalogManager;
pub use picker::{picker_entries, picker_entries_for_category};
pub use presentation::prefers_emoji_presentation;
pub use search::search_emoji;

#[cfg(test)]
#[path = "../tests/unit/emoji_tests.rs"]
mod tests;
