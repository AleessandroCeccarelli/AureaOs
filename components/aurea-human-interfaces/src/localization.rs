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

mod menu_text;
mod settings_text;

pub use menu_text::menu_command_label;
pub use settings_text::SettingsText;

#[cfg(test)]
mod tests {
    use super::{Locale, SettingsText};

    #[test]
    fn regional_language_tags_resolve_to_supported_languages() {
        assert_eq!(Locale::from_language_tag("it_IT.UTF-8"), Locale::Italian);
        assert_eq!(
            Locale::from_language_tag("en-GB"),
            Locale::EnglishUnitedKingdom
        );
    }

    #[test]
    fn supported_languages_are_recognized_and_unknown_languages_fall_back_to_english() {
        assert_eq!(Locale::from_language_tag("fr-FR"), Locale::French);
        assert_eq!(Locale::from_language_tag(""), Locale::EnglishUnitedStates);
        assert_eq!(Locale::default(), Locale::Italian);
        assert_eq!(Locale::from_language_tag("C"), Locale::EnglishUnitedStates);
        assert_eq!(
            Locale::from_language_tag("POSIX"),
            Locale::EnglishUnitedStates
        );
        assert_eq!(Locale::from_language_tag("de_DE.UTF-8"), Locale::German);
        assert_eq!(Locale::from_language_tag("pt"), Locale::Portuguese);
        assert_eq!(Locale::from_language_tag("pt-PT"), Locale::Portuguese);
        assert_eq!(Locale::from_language_tag("pt_PT.UTF-8"), Locale::Portuguese);
        assert_eq!(
            Locale::from_language_tag("pt-BR"),
            Locale::EnglishUnitedStates
        );
        assert_eq!(Locale::Portuguese.language_tag(), "pt");
        assert_eq!(Locale::Portuguese.native_name(), "Português");
        assert_eq!(Locale::Portuguese.flag_asset_name(), "pt");
        assert_eq!(
            Locale::from_language_tag("zh_CN"),
            Locale::EnglishUnitedStates
        );
        assert_eq!(Locale::SUPPORTED.len(), 7);
        assert!(Locale::SUPPORTED.into_iter().all(Locale::is_supported));
        assert!(!Locale::Japanese.is_supported());
        assert!(!Locale::ChineseSimplified.is_supported());
        assert_eq!(Locale::EnglishUnitedKingdom.language_tag(), "en-GB");
        assert_eq!(
            Locale::from_language_tag("en_GB.UTF-8"),
            Locale::EnglishUnitedKingdom
        );
        assert_eq!(Locale::from_language_tag("it_IT@euro"), Locale::Italian);
        assert_eq!(
            Locale::from_language_tag("pt_BR.UTF-8@euro"),
            Locale::EnglishUnitedStates
        );
        assert_eq!(
            Locale::from_language_tag("ar-SA"),
            Locale::EnglishUnitedStates
        );
        assert_eq!(Locale::EnglishUnitedStates.flag_asset_name(), "us");
        assert_eq!(Locale::EnglishUnitedKingdom.flag_asset_name(), "gb");
        assert_eq!(
            Locale::EnglishUnitedStates.native_name(),
            "English (United States)"
        );
    }

    #[test]
    fn translated_settings_catalogs_cover_every_settings_message() {
        let locales = Locale::SUPPORTED;
        let messages = [
            SettingsText::WindowTitle,
            SettingsText::UntitledWindow,
            SettingsText::SnapAssistTitle,
            SettingsText::SnapAssistHint,
            SettingsText::SearchPlaceholder,
            SettingsText::Overview,
            SettingsText::OpenWindows,
            SettingsText::ChooseLayout,
            SettingsText::SnapLayoutTwoColumns,
            SettingsText::SnapLayoutTwoColumnsPrimary,
            SettingsText::SnapLayoutThreeColumns,
            SettingsText::SnapLayoutThreeAreas,
            SettingsText::SnapLayoutFourAreas,
            SettingsText::SnapLayoutThreeColumnsPrimary,
            SettingsText::SnapLayoutTwoColumnsDescription,
            SettingsText::SnapLayoutTwoColumnsPrimaryDescription,
            SettingsText::SnapLayoutThreeColumnsDescription,
            SettingsText::SnapLayoutThreeAreasDescription,
            SettingsText::SnapLayoutFourAreasDescription,
            SettingsText::SnapLayoutThreeColumnsPrimaryDescription,
            SettingsText::TwoColumns,
            SettingsText::ThreeAreas,
            SettingsText::FourAreas,
            SettingsText::LauncherSearchPlaceholder,
            SettingsText::Favorites,
            SettingsText::AllApplications,
            SettingsText::Desktop,
            SettingsText::CreateFolder,
            SettingsText::UseAsWallpaper,
            SettingsText::DisplaySettings,
            SettingsText::Personalization,
            SettingsText::General,
            SettingsText::Appearance,
            SettingsText::DisplayVideo,
            SettingsText::Network,
            SettingsText::BluetoothDevices,
            SettingsText::Sound,
            SettingsText::Power,
            SettingsText::Keyboard,
            SettingsText::Pointing,
            SettingsText::WindowManagement,
            SettingsText::WindowManagementDescription,
            SettingsText::SnapEnabled,
            SettingsText::SnapEnabledDescription,
            SettingsText::AutomaticTilingEnabled,
            SettingsText::AutomaticTilingEnabledDescription,
            SettingsText::ActiveWorkspace,
            SettingsText::TilingAutomatic,
            SettingsText::TilingManual,
            SettingsText::TilingFloating,
            SettingsText::TilingSplitDirection,
            SettingsText::TilingMasterRatio,
            SettingsText::TilingGap,
            SettingsText::PrivacySecurity,
            SettingsText::Accessibility,
            SettingsText::About,
            SettingsText::Language,
            SettingsText::LanguageDescription,
            SettingsText::Italian,
            SettingsText::EnglishUnitedStates,
            SettingsText::EnglishUnitedKingdom,
            SettingsText::PowerShutdown,
            SettingsText::PowerRestart,
            SettingsText::PowerSuspend,
            SettingsText::ConfirmShutdown,
            SettingsText::ConfirmRestart,
            SettingsText::ConfirmSuspend,
            SettingsText::ConfirmAction,
            SettingsText::Cancel,
            SettingsText::PowerRequestAccepted,
            SettingsText::PowerRequestDenied,
            SettingsText::PowerRequestFailed,
            SettingsText::PowerRequestExpired,
            SettingsText::PowerUnavailable,
            SettingsText::PowerRequestPending,
            SettingsText::PowerRequestCancelled,
        ];

        for locale in locales {
            for message in messages {
                assert!(
                    !message.resolve(locale).is_empty(),
                    "empty Settings translation for {}",
                    locale.language_tag()
                );
            }
            // US English is the source catalog, and UK English currently
            // shares it. Only locales with independent catalogs must translate
            // the title away from the source string.
            if !matches!(
                locale,
                Locale::EnglishUnitedStates | Locale::EnglishUnitedKingdom
            ) {
                assert_ne!(
                    SettingsText::WindowTitle.resolve(locale),
                    "Settings",
                    "missing Settings title translation for {}",
                    locale.language_tag()
                );
            }
        }
    }

    #[test]
    fn deferred_languages_fall_back_to_us_english() {
        for tag in ["ar-SA", "nl-NL", "pl-PL", "ru-RU", "ja-JP", "zh-CN"] {
            assert_eq!(
                Locale::from_language_tag(tag),
                Locale::EnglishUnitedStates,
                "deferred locale {tag} must use the English fallback"
            );
        }
    }

    #[test]
    fn settings_labels_are_available_in_both_initial_languages() {
        assert_eq!(
            SettingsText::WindowTitle.resolve(Locale::Italian),
            "Impostazioni"
        );
        assert_eq!(
            SettingsText::WindowTitle.resolve(Locale::EnglishUnitedStates),
            "Settings"
        );
        assert_eq!(SettingsText::Network.resolve(Locale::Italian), "Rete");
        assert_eq!(
            SettingsText::Network.resolve(Locale::EnglishUnitedStates),
            "Network"
        );
        assert_eq!(
            SettingsText::WindowManagement.resolve(Locale::Italian),
            "Finestre e tiling"
        );
        assert_eq!(
            SettingsText::WindowManagement.resolve(Locale::EnglishUnitedStates),
            "Windows & Tiling"
        );
        assert_eq!(
            SettingsText::PowerShutdown.resolve(Locale::Italian),
            "Spegni"
        );
        assert_eq!(
            SettingsText::PowerShutdown.resolve(Locale::EnglishUnitedStates),
            "Shut down"
        );
        assert_eq!(
            SettingsText::PowerSuspend.resolve(Locale::Italian),
            "Standby"
        );
        assert_eq!(
            SettingsText::PowerSuspend.resolve(Locale::EnglishUnitedStates),
            "Sleep"
        );
    }
}
