// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli
//! Generated Unicode catalog entries and validated selections.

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

/// A selected catalog emoji ready to be returned to any application client.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EmojiSelection {
    glyph: String,
}

impl EmojiSelection {
    /// Accepts only a base catalog entry or a catalog-defined variant.
    ///
    /// This keeps applications from manufacturing unsupported variant
    /// relationships and ensures every client shares the same catalog rules.
    pub fn from_glyph(glyph: impl Into<String>) -> Option<Self> {
        let glyph = glyph.into();
        let is_catalog_entry = EMOJI_CATALOG.iter().any(|entry| entry.glyph == glyph);
        let is_variant = EMOJI_VARIANTS.iter().any(|variant| variant.glyph == glyph);
        (is_catalog_entry || is_variant).then_some(Self { glyph })
    }

    /// Returns the selected Unicode grapheme sequence.
    pub fn glyph(&self) -> &str {
        &self.glyph
    }

    /// Consumes the selection and returns its Unicode grapheme sequence.
    pub fn into_glyph(self) -> String {
        self.glyph
    }
}

/// Describes a Unicode-defined variant relationship for the picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmojiVariantKind {
    SkinTone,
}

/// A variant remains attached to its base emoji rather than becoming a category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmojiVariant {
    pub base_glyph: &'static str,
    pub glyph: &'static str,
    pub kind: EmojiVariantKind,
}


// The catalog is generated from pinned Unicode and CLDR source data.
include!("../emoji_catalog_generated.rs");

pub fn emoji_variants(base_glyph: &str) -> impl Iterator<Item = &'static EmojiVariant> {
    EMOJI_VARIANTS
        .iter()
        .filter(move |variant| variant.base_glyph == base_glyph)
}

/// Returns a category label in the active AureaOS interface language.
///
/// Search keywords are multilingual and independent of this presentation
/// label, so users can search with imported CLDR languages while keeping the
/// desktop's selected language unchanged.
