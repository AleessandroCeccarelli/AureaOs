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
    Italian,
    #[default]
    English,
}

impl Locale {
    /// Returns the canonical BCP 47 language tag.
    pub const fn language_tag(self) -> &'static str {
        match self {
            Self::Italian => "it-IT",
            Self::English => "en-US",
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

    /// Resolves a system language tag to one of the currently supported locales.
    ///
    /// Regional variants are accepted; unsupported languages use English until
    /// an explicit supported-language preference is selected.
    pub fn from_language_tag(tag: &str) -> Self {
        let language = tag
            .split(['-', '_', '.'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();

        match language.as_str() {
            "it" => Self::Italian,
            "en" => Self::English,
            _ => Self::default(),
        }
    }
}

/// Stable message identifiers used by the System Settings interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsText {
    WindowTitle,
    SearchPlaceholder,
    General,
    Appearance,
    DisplayVideo,
    Network,
    BluetoothDevices,
    Sound,
    Power,
    KeyboardMouseTouchpad,
    WindowManagement,
    WindowManagementDescription,
    SnapEnabled,
    SnapEnabledDescription,
    AutomaticTilingEnabled,
    AutomaticTilingEnabledDescription,
    ActiveWorkspace,
    TilingAutomatic,
    TilingManual,
    TilingFloating,
    TilingSplitDirection,
    TilingMasterRatio,
    TilingGap,
    PrivacySecurity,
    Accessibility,
    About,
    Language,
    LanguageDescription,
    Italian,
    English,
    PowerShutdown,
    PowerRestart,
    PowerSuspend,
    ConfirmShutdown,
    ConfirmRestart,
    PowerUnavailable,
    PowerRequestPending,
    PowerRequestCancelled,
}

impl SettingsText {
    /// Returns the localized text for this stable message identifier.
    pub const fn resolve(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::Italian, Self::WindowTitle) => "Impostazioni",
            (Locale::Italian, Self::SearchPlaceholder) => "Cerca nelle impostazioni",
            (Locale::Italian, Self::General) => "Generali",
            (Locale::Italian, Self::Appearance) => "Aspetto",
            (Locale::Italian, Self::DisplayVideo) => "Schermo e video",
            (Locale::Italian, Self::Network) => "Rete",
            (Locale::Italian, Self::BluetoothDevices) => "Bluetooth e dispositivi",
            (Locale::Italian, Self::Sound) => "Audio",
            (Locale::Italian, Self::Power) => "Alimentazione",
            (Locale::Italian, Self::KeyboardMouseTouchpad) => "Tastiera e touchpad",
            (Locale::Italian, Self::WindowManagement) => "Finestre e tiling",
            (Locale::Italian, Self::WindowManagementDescription) => {
                "Organizza le finestre e personalizza gli spazi di lavoro"
            }
            (Locale::Italian, Self::SnapEnabled) => "Affiancamento Snap",
            (Locale::Italian, Self::SnapEnabledDescription) => {
                "Attiva l’aggancio ai bordi e i layout delle finestre"
            }
            (Locale::Italian, Self::AutomaticTilingEnabled) => "Tiling automatico",
            (Locale::Italian, Self::AutomaticTilingEnabledDescription) => {
                "Disponi automaticamente le finestre nello spazio di lavoro attivo"
            }
            (Locale::Italian, Self::ActiveWorkspace) => "Spazio di lavoro attivo",
            (Locale::Italian, Self::TilingAutomatic) => "Automatico",
            (Locale::Italian, Self::TilingManual) => "Manuale",
            (Locale::Italian, Self::TilingFloating) => "Finestre mobili",
            (Locale::Italian, Self::TilingSplitDirection) => "Direzione divisione",
            (Locale::Italian, Self::TilingMasterRatio) => "Proporzione principale",
            (Locale::Italian, Self::TilingGap) => "Spaziatura",
            (Locale::Italian, Self::PrivacySecurity) => "Privacy e sicurezza",
            (Locale::Italian, Self::Accessibility) => "Accessibilità",
            (Locale::Italian, Self::About) => "Informazioni",
            (Locale::Italian, Self::Language) => "Lingua",
            (Locale::Italian, Self::LanguageDescription) => {
                "Lingua utilizzata nell'interfaccia di AureaOS"
            }
            (Locale::Italian, Self::Italian) => "Italiano",
            (Locale::Italian, Self::English) => "Inglese",
            (Locale::Italian, Self::PowerShutdown) => "Spegni",
            (Locale::Italian, Self::PowerRestart) => "Riavvia",
            (Locale::Italian, Self::PowerSuspend) => "Standby",
            (Locale::Italian, Self::ConfirmShutdown) => "Vuoi spegnere AureaOS?",
            (Locale::Italian, Self::ConfirmRestart) => "Vuoi riavviare AureaOS?",
            (Locale::Italian, Self::PowerUnavailable) => {
                "Servizio di alimentazione non disponibile"
            }
            (Locale::Italian, Self::PowerRequestPending) => "Richiesta di alimentazione in corso",
            (Locale::Italian, Self::PowerRequestCancelled) => "Operazione annullata",

            (Locale::English, Self::WindowTitle) => "Settings",
            (Locale::English, Self::SearchPlaceholder) => "Search settings",
            (Locale::English, Self::General) => "General",
            (Locale::English, Self::Appearance) => "Appearance",
            (Locale::English, Self::DisplayVideo) => "Display & Video",
            (Locale::English, Self::Network) => "Network",
            (Locale::English, Self::BluetoothDevices) => "Bluetooth & Devices",
            (Locale::English, Self::Sound) => "Sound",
            (Locale::English, Self::Power) => "Power",
            (Locale::English, Self::KeyboardMouseTouchpad) => "Keyboard & Touchpad",
            (Locale::English, Self::WindowManagement) => "Windows & Tiling",
            (Locale::English, Self::WindowManagementDescription) => {
                "Arrange windows and customize each workspace"
            }
            (Locale::English, Self::SnapEnabled) => "Snap layouts",
            (Locale::English, Self::SnapEnabledDescription) => {
                "Enable edge snapping and window layout suggestions"
            }
            (Locale::English, Self::AutomaticTilingEnabled) => "Automatic tiling",
            (Locale::English, Self::AutomaticTilingEnabledDescription) => {
                "Automatically arrange windows in the active workspace"
            }
            (Locale::English, Self::ActiveWorkspace) => "Active workspace",
            (Locale::English, Self::TilingAutomatic) => "Automatic",
            (Locale::English, Self::TilingManual) => "Manual",
            (Locale::English, Self::TilingFloating) => "Floating windows",
            (Locale::English, Self::TilingSplitDirection) => "Split direction",
            (Locale::English, Self::TilingMasterRatio) => "Master ratio",
            (Locale::English, Self::TilingGap) => "Window gap",
            (Locale::English, Self::PrivacySecurity) => "Privacy & Security",
            (Locale::English, Self::Accessibility) => "Accessibility",
            (Locale::English, Self::About) => "About",
            (Locale::English, Self::Language) => "Language",
            (Locale::English, Self::LanguageDescription) => {
                "Language used by the AureaOS interface"
            }
            (Locale::English, Self::Italian) => "Italian",
            (Locale::English, Self::English) => "English",
            (Locale::English, Self::PowerShutdown) => "Shut down",
            (Locale::English, Self::PowerRestart) => "Restart",
            (Locale::English, Self::PowerSuspend) => "Sleep",
            (Locale::English, Self::ConfirmShutdown) => "Shut down AureaOS?",
            (Locale::English, Self::ConfirmRestart) => "Restart AureaOS?",
            (Locale::English, Self::PowerUnavailable) => "Power service unavailable",
            (Locale::English, Self::PowerRequestPending) => "Power request in progress",
            (Locale::English, Self::PowerRequestCancelled) => "Operation cancelled",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Locale, SettingsText};

    #[test]
    fn regional_language_tags_resolve_to_supported_languages() {
        assert_eq!(Locale::from_language_tag("it_IT.UTF-8"), Locale::Italian);
        assert_eq!(Locale::from_language_tag("en-GB"), Locale::English);
    }

    #[test]
    fn unsupported_languages_fall_back_to_english() {
        assert_eq!(Locale::from_language_tag("fr-FR"), Locale::English);
        assert_eq!(Locale::from_language_tag(""), Locale::English);
    }

    #[test]
    fn settings_labels_are_available_in_both_initial_languages() {
        assert_eq!(
            SettingsText::WindowTitle.resolve(Locale::Italian),
            "Impostazioni"
        );
        assert_eq!(
            SettingsText::WindowTitle.resolve(Locale::English),
            "Settings"
        );
        assert_eq!(SettingsText::Network.resolve(Locale::Italian), "Rete");
        assert_eq!(SettingsText::Network.resolve(Locale::English), "Network");
        assert_eq!(
            SettingsText::WindowManagement.resolve(Locale::Italian),
            "Finestre e tiling"
        );
        assert_eq!(
            SettingsText::WindowManagement.resolve(Locale::English),
            "Windows & Tiling"
        );
        assert_eq!(
            SettingsText::PowerShutdown.resolve(Locale::Italian),
            "Spegni"
        );
        assert_eq!(
            SettingsText::PowerShutdown.resolve(Locale::English),
            "Shut down"
        );
        assert_eq!(
            SettingsText::PowerSuspend.resolve(Locale::Italian),
            "Standby"
        );
        assert_eq!(SettingsText::PowerSuspend.resolve(Locale::English), "Sleep");
    }
}
