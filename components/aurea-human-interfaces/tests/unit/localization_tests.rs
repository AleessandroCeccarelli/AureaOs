// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from components/aurea-human-interfaces/src/localization.rs.
use super::{
    Locale, NotificationCenterText, NotificationSettingsText, NotificationText, QuickTilesText,
    SettingsText, TerminalText,
};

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

#[test]
fn clipboard_history_flyout_has_text_for_every_locale() {
    use crate::localization::ClipboardHistoryText;
    let locales = [
        Locale::Italian,
        Locale::EnglishUnitedStates,
        Locale::EnglishUnitedKingdom,
        Locale::German,
        Locale::French,
        Locale::Spanish,
        Locale::Portuguese,
        Locale::Dutch,
        Locale::Polish,
        Locale::Russian,
        Locale::Japanese,
        Locale::ChineseSimplified,
    ];
    for locale in locales {
        for id in [
            ClipboardHistoryText::Title,
            ClipboardHistoryText::Empty,
            ClipboardHistoryText::TurnedOff,
            ClipboardHistoryText::TurnOn,
        ] {
            assert!(!id.resolve(locale).is_empty());
        }
    }
}

#[test]
fn terminal_text_is_complete_and_keeps_its_placeholders() {
    for locale in Locale::SUPPORTED {
        for id in TerminalText::ALL {
            assert!(!id.resolve(locale).trim().is_empty(), "{id:?} {locale:?}");
        }
        for placeholder in ["{tab}", "{time}"] {
            assert!(
                TerminalText::FinishedBody
                    .resolve(locale)
                    .contains(placeholder)
            );
            assert!(
                TerminalText::FailedBody
                    .resolve(locale)
                    .contains(placeholder)
            );
        }
        assert!(TerminalText::FailedBody.resolve(locale).contains("{code}"));
    }
    assert_eq!(
        TerminalText::NewTab.resolve(Locale::Italian),
        "Nuova scheda"
    );
    assert_eq!(
        TerminalText::NewTab.resolve(Locale::EnglishUnitedKingdom),
        TerminalText::NewTab.resolve(Locale::EnglishUnitedStates)
    );
    // A locale without a catalog yet falls back to English, never to nothing.
    assert_eq!(
        TerminalText::Copy.resolve(Locale::Japanese),
        TerminalText::Copy.resolve(Locale::EnglishUnitedStates)
    );
}

#[test]
fn notification_text_is_complete_in_every_supported_locale() {
    for locale in Locale::SUPPORTED {
        for id in NotificationText::ALL {
            assert!(!id.resolve(locale).trim().is_empty(), "{id:?} {locale:?}");
        }
    }
    assert_eq!(
        NotificationText::ClearAll.resolve(Locale::Italian),
        "Chiudi tutte"
    );
    assert_eq!(
        NotificationText::ClearAll.resolve(Locale::Japanese),
        NotificationText::ClearAll.resolve(Locale::EnglishUnitedStates)
    );
}

#[test]
fn notification_settings_text_is_complete_and_localized() {
    for locale in Locale::SUPPORTED {
        for id in NotificationSettingsText::ALL {
            assert!(!id.resolve(locale).trim().is_empty(), "{id:?} {locale:?}");
        }
    }
    assert_eq!(
        NotificationSettingsText::DoNotDisturbTitle.resolve(Locale::Italian),
        "Non disturbare"
    );
    assert_eq!(
        NotificationSettingsText::Remove.resolve(Locale::Japanese),
        "Remove"
    );
}

#[test]
fn quick_tiles_text_is_complete_and_localized() {
    for locale in Locale::SUPPORTED {
        for id in QuickTilesText::ALL {
            assert!(!id.resolve(locale).trim().is_empty(), "{id:?} {locale:?}");
        }
    }
    assert_eq!(
        QuickTilesText::AirplaneMode.resolve(Locale::Italian),
        "Modalità aereo"
    );
}

#[test]
fn notification_center_text_is_complete_and_localized() {
    for locale in Locale::SUPPORTED {
        for id in NotificationCenterText::ALL {
            assert!(!id.resolve(locale).trim().is_empty(), "{id:?} {locale:?}");
        }
    }
    assert_eq!(
        NotificationCenterText::ClearAll.resolve(Locale::Italian),
        "Cancella tutto"
    );
}
