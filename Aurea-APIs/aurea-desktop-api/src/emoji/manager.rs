// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli
//! Stateless coordinator for the shared emoji catalog operations.

use super::{
    categories::{EMOJI_CATEGORIES, EmojiCategory, category_label},
    catalog::{EmojiEntry, EmojiSelection, EmojiVariant},
    picker::picker_entries_for_category,
    presentation::prefers_emoji_presentation,
    search::search_emoji,
};

/// Coordinates catalog selection, search, variants and presentation policy.
#[derive(Debug, Clone, Copy, Default)]
pub struct EmojiCatalogManager;

impl EmojiCatalogManager {
    pub fn categories(&self) -> &'static [EmojiCategory] {
        EMOJI_CATEGORIES
    }

    pub fn search(&self, query: &str) -> Vec<&'static EmojiEntry> {
        search_emoji(query).collect()
    }

    pub fn picker(
        &self,
        query: &str,
        category: &str,
        recents: &[String],
    ) -> Vec<&'static EmojiEntry> {
        picker_entries_for_category(query, category, recents)
    }

    pub fn select(&self, glyph: impl Into<String>) -> Option<EmojiSelection> {
        EmojiSelection::from_glyph(glyph)
    }

    pub fn category_label(&self, category: &str, language: &str) -> &'static str {
        category_label(category, language)
    }

    pub fn prefers_emoji_presentation(&self, grapheme: &str) -> bool {
        prefers_emoji_presentation(grapheme)
    }

    pub fn variants(&self, base: &str) -> impl Iterator<Item = &'static EmojiVariant> {
        super::catalog::emoji_variants(base)
    }
}
