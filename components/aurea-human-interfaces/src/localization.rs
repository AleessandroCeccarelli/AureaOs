// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared localization primitives for first-party AureaOS interfaces.
//!
//! UI code stores stable message identifiers and resolves them at presentation
//! time. User-visible strings must not be used as program identifiers.

/// Supported UI language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Locale {
    #[default]
    Italian,
    EnglishUnitedStates,
    EnglishUnitedKingdom,
    German,
    French,
    Spanish,
    Portuguese,
    Dutch,
    Polish,
    Russian,
    Japanese,
    ChineseSimplified,
}

impl Locale {
    /// Every locale currently recognized by AureaOS, in Settings display order.
    // #PrimaLaLingua: Italiano apre l'elenco ed è la lingua predefinita di AureaOS.
    pub const SUPPORTED: [Self; 7] = [
        Self::Italian,
        Self::EnglishUnitedStates,
        Self::EnglishUnitedKingdom,
        Self::German,
        Self::French,
        Self::Spanish,
        Self::Portuguese,
    ];

    /// Returns whether this locale is part of the currently supported UI set.
    /// Deferred locale variants remain reserved for future catalogs but must not
    /// bypass the public locale registry when supplied by external callers.
    pub const fn is_supported(self) -> bool {
        matches!(
            self,
            Self::Italian
                | Self::EnglishUnitedStates
                | Self::EnglishUnitedKingdom
                | Self::German
                | Self::French
                | Self::Spanish
                | Self::Portuguese
        )
    }

    /// Returns the canonical BCP 47 language tag used for persistence.
    pub const fn language_tag(self) -> &'static str {
        match self {
            Self::Italian => "it-IT",
            Self::EnglishUnitedStates => "en-US",
            Self::EnglishUnitedKingdom => "en-GB",
            Self::German => "de-DE",
            Self::French => "fr-FR",
            Self::Spanish => "es-ES",
            Self::Portuguese => "pt",
            Self::Dutch => "nl-NL",
            Self::Polish => "pl-PL",
            Self::Russian => "ru-RU",
            Self::Japanese => "ja-JP",
            Self::ChineseSimplified => "zh-CN",
        }
    }

    /// Returns the language's native display name.
    pub const fn native_name(self) -> &'static str {
        match self {
            Self::Italian => "Italiano",
            Self::EnglishUnitedStates => "English (United States)",
            Self::EnglishUnitedKingdom => "English (United Kingdom)",
            Self::German => "Deutsch",
            Self::French => "Français",
            Self::Spanish => "Español",
            Self::Portuguese => "Português",
            Self::Dutch => "Nederlands",
            Self::Polish => "Polski",
            Self::Russian => "Русский",
            Self::Japanese => "日本語",
            Self::ChineseSimplified => "简体中文",
        }
    }

    /// Returns the ISO 3166-1 alpha-2 asset key for the locale's representative flag.
    ///
    /// Flags are visual aids only; native language names remain the authoritative
    /// labels, especially for regional variants such as US and UK English.
    pub const fn flag_asset_name(self) -> &'static str {
        match self {
            Self::Italian => "it",
            Self::EnglishUnitedStates => "us",
            Self::EnglishUnitedKingdom => "gb",
            Self::German => "de",
            Self::French => "fr",
            Self::Spanish => "es",
            Self::Portuguese => "pt",
            Self::Dutch => "nl",
            Self::Polish => "pl",
            Self::Russian => "ru",
            Self::Japanese => "jp",
            Self::ChineseSimplified => "cn",
        }
    }

    /// Resolves the current process locale using standard POSIX environment
    /// variables. LC_ALL takes precedence over LC_MESSAGES and LANG.
    pub fn from_environment() -> Self {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|value| !value.is_empty())
            .map(|tag| Self::from_language_tag(&tag))
            .unwrap_or_default()
    }

    /// Resolves a language tag by language and recognized regional preference.
    /// Unknown languages safely fall back to US English.
    pub fn from_language_tag(tag: &str) -> Self {
        let normalized = tag
            .split(['.', '@'])
            .next()
            .unwrap_or_default()
            .replace('_', "-")
            .to_ascii_lowercase();
        match normalized.as_str() {
            "it" | "it-it" => Self::Italian,
            "en-gb" | "en-uk" => Self::EnglishUnitedKingdom,
            "en" | "en-us" => Self::EnglishUnitedStates,
            "de" | "de-de" => Self::German,
            "fr" | "fr-fr" => Self::French,
            "es" | "es-es" => Self::Spanish,
            "pt" | "pt-pt" => Self::Portuguese,
            _ => Self::EnglishUnitedStates,
        }
    }
}

mod clipboard_text;
mod conspectus_text;
mod menu_text;
mod notification_center_text;
mod notification_settings_text;
mod notification_text;
mod quick_tiles_text;
mod settings_text;
mod shield_protection_text;
mod shield_degradation_text;
mod terminal_text;

pub use clipboard_text::ClipboardHistoryText;
pub use conspectus_text::ConspectusText;
pub use menu_text::menu_command_label;
pub use notification_center_text::NotificationCenterText;
pub use notification_settings_text::NotificationSettingsText;
pub use notification_text::NotificationText;
pub use quick_tiles_text::QuickTilesText;
pub use settings_text::SettingsText;
pub use shield_protection_text::ShieldProtectionText;
pub use shield_degradation_text::ShieldDegradationText;
pub use terminal_text::TerminalText;

#[cfg(test)]
#[path = "../tests/unit/localization_tests.rs"]
mod tests;
