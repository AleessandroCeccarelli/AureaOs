// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared, provider-independent contracts for system language services.
//!
//! These types describe requests and results only. Dictionary data, spelling
//! engines, personal-word storage and IPC service processes live elsewhere.

use serde::{Deserialize, Serialize};

/// A language supported by the initial AureaOS system dictionary catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WritingLanguage {
    Italian,
    EnglishUnitedStates,
    EnglishUnitedKingdom,
    German,
    French,
    Spanish,
    PortugueseBrazil,
}

impl WritingLanguage {
    /// Initial language catalog, in AureaOS Settings display order.
    pub const SUPPORTED: [Self; 7] = [
        Self::Italian,
        Self::EnglishUnitedStates,
        Self::EnglishUnitedKingdom,
        Self::German,
        Self::French,
        Self::Spanish,
        Self::PortugueseBrazil,
    ];

    /// Canonical BCP 47 tag.
    pub const fn language_tag(self) -> &'static str {
        match self {
            Self::Italian => "it-IT",
            Self::EnglishUnitedStates => "en-US",
            Self::EnglishUnitedKingdom => "en-GB",
            Self::German => "de-DE",
            Self::French => "fr-FR",
            Self::Spanish => "es-ES",
            Self::PortugueseBrazil => "pt-BR",
        }
    }

    /// Resolves a supported BCP 47 tag. Unknown languages are never guessed.
    pub fn from_language_tag(tag: &str) -> Option<Self> {
        let normalized = tag
            .split('.')
            .next()
            .unwrap_or_default()
            .replace('_', "-")
            .to_ascii_lowercase();

        match normalized.as_str() {
            "it" | "it-it" => Some(Self::Italian),
            "en" | "en-us" => Some(Self::EnglishUnitedStates),
            "en-gb" | "en-uk" => Some(Self::EnglishUnitedKingdom),
            "de" | "de-de" => Some(Self::German),
            "fr" | "fr-fr" => Some(Self::French),
            "es" | "es-es" => Some(Self::Spanish),
            "pt" | "pt-br" => Some(Self::PortugueseBrazil),
            _ => None,
        }
    }
}

/// A bounded request to check spelling in one explicitly selected language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellcheckRequest {
    pub text: String,
    pub language: WritingLanguage,
}

/// One misspelled token and its ordered replacement suggestions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellingIssue {
    pub start_byte: usize,
    pub end_byte: usize,
    pub word: String,
    pub suggestions: Vec<String>,
}

/// Result of a system spellcheck operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellcheckResult {
    pub language: WritingLanguage,
    pub issues: Vec<SpellingIssue>,
}

/// A dictionary lookup request for a single term.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictionaryLookupRequest {
    pub term: String,
    pub language: WritingLanguage,
}

/// A concise dictionary definition returned by the system language service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictionaryDefinition {
    pub term: String,
    pub language: WritingLanguage,
    pub part_of_speech: Option<String>,
    pub definitions: Vec<String>,
    pub examples: Vec<String>,
}

/// A user-approved personal dictionary mutation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PersonalDictionaryChange {
    Add {
        word: String,
        language: WritingLanguage,
    },
    Remove {
        word: String,
        language: WritingLanguage,
    },
}

/// Explicit service failures; unavailable language data must not look like a
/// successful check with zero spelling issues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LanguageServiceError {
    UnsupportedLanguage,
    DictionaryUnavailable,
    RequestTooLarge,
    InvalidTextRange,
    PermissionDenied,
    ServiceUnavailable,
}
