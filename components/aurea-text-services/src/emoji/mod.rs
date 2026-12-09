// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Text Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared emoji catalog queries, selection and recent-use provider.

mod recents;

pub use recents::EmojiRecents;

use aurea_desktop_api::emoji::{self, EmojiEntry, EmojiSelection};

/// Cloneable access to the canonical emoji catalog and shared recent-use state.
#[derive(Clone, Default)]
pub struct EmojiService {
    recents: EmojiRecents,
}

impl EmojiService {
    /// Returns the canonical catalog.
    pub fn catalog(&self) -> &'static [EmojiEntry] {
        emoji::EMOJI_CATALOG
    }

    /// Searches the canonical catalog using shared ranking semantics.
    pub fn search(&self, query: &str) -> Vec<&'static EmojiEntry> {
        emoji::search_emoji(query).collect()
    }

    /// Returns the picker page using the shared query/category/recents rules.
    pub fn picker_page(&self, query: &str, category: &str) -> Vec<&'static EmojiEntry> {
        let recents = self.recents.snapshot();
        emoji::picker_entries_for_category(query, category, &recents)
    }

    /// Returns Unicode-defined variants for a base emoji.
    pub fn variants(&self, base_glyph: &str) -> Vec<&'static emoji::EmojiVariant> {
        emoji::emoji_variants(base_glyph).collect()
    }

    /// Validates a selected glyph against the canonical catalog.
    pub fn select(&self, glyph: impl Into<String>) -> Option<EmojiSelection> {
        EmojiSelection::from_glyph(glyph)
    }

    /// Records a successfully delivered catalog emoji.
    pub fn record_accepted(&self, glyph: &str) -> std::io::Result<()> {
        self.recents.record(glyph)
    }

    /// Returns recent emoji, most recent first.
    pub fn recent(&self) -> Vec<String> {
        self.recents.snapshot()
    }
}

/// Returns the canonical picker page for a supplied recent-use snapshot.
pub fn picker_page(
    query: &str,
    category: &str,
    recents: &[String],
) -> Vec<&'static EmojiEntry> {
    emoji::picker_entries_for_category(query, category, recents)
}

/// Returns Unicode-defined variants for a base emoji without exposing provider state.
pub fn variants(base_glyph: &str) -> impl Iterator<Item = &'static emoji::EmojiVariant> {
    emoji::emoji_variants(base_glyph)
}

/// Returns the localized category label from the shared catalog contract.
pub fn category_label(category_id: &str, language_tag: &str) -> &'static str {
    emoji::category_label(category_id, language_tag)
}
