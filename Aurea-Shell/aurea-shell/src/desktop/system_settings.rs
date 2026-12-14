// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Navigation state and stable sections for the native System Settings panel.
//!
//! This module contains presentation-independent navigation and locale preference.
//! A category
//! becomes functional when its shell view is connected to the owning system
//! service; unavailable services must never be represented as working controls.

use aurea_human_interfaces::localization::{Locale, SettingsText};

/// A first-party section in AureaOS System Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SettingsCategory {
    #[default]
    General,
    Appearance,
    DisplayVideo,
    Network,
    BluetoothDevices,
    Sound,
    Power,
    Keyboard,
    Pointing,
    WindowManagement,
    PrivacySecurity,
    Accessibility,
    About,
}

impl SettingsCategory {
    /// Converts the Shell category to the stable Desktop API navigation identifier.
    pub const fn api_section(self) -> aurea_desktop_api::desktop_interaction::SettingsSection {
        use aurea_desktop_api::desktop_interaction::SettingsSection as Section;
        match self {
            Self::General => Section::General,
            Self::Appearance => Section::Appearance,
            Self::DisplayVideo => Section::DisplayVideo,
            Self::Network => Section::Network,
            Self::BluetoothDevices => Section::BluetoothDevices,
            Self::Sound => Section::Sound,
            Self::Power => Section::Power,
            Self::Keyboard => Section::Keyboard,
            Self::Pointing => Section::Pointing,
            Self::WindowManagement => Section::WindowManagement,
            Self::PrivacySecurity => Section::PrivacySecurity,
            Self::Accessibility => Section::Accessibility,
            Self::About => Section::About,
        }
    }

    /// Converts a Desktop API navigation identifier to the Shell-owned category.
    pub const fn from_api_section(
        section: aurea_desktop_api::desktop_interaction::SettingsSection,
    ) -> Self {
        use aurea_desktop_api::desktop_interaction::SettingsSection as Section;
        match section {
            Section::General => Self::General,
            Section::Appearance => Self::Appearance,
            Section::DisplayVideo => Self::DisplayVideo,
            Section::Network => Self::Network,
            Section::BluetoothDevices => Self::BluetoothDevices,
            Section::Sound => Self::Sound,
            Section::Power => Self::Power,
            Section::Keyboard => Self::Keyboard,
            Section::Pointing => Self::Pointing,
            Section::WindowManagement => Self::WindowManagement,
            Section::PrivacySecurity => Self::PrivacySecurity,
            Section::Accessibility => Self::Accessibility,
            Section::About => Self::About,
        }
    }

    /// Returns the localized category label without using text as an identifier.
    pub const fn label(self, locale: Locale) -> &'static str {
        let text = match self {
            Self::General => SettingsText::General,
            Self::Appearance => SettingsText::Appearance,
            Self::DisplayVideo => SettingsText::DisplayVideo,
            Self::Network => SettingsText::Network,
            Self::BluetoothDevices => SettingsText::BluetoothDevices,
            Self::Sound => SettingsText::Sound,
            Self::Power => SettingsText::Power,
            Self::Keyboard => SettingsText::Keyboard,
            Self::Pointing => SettingsText::Pointing,
            Self::WindowManagement => SettingsText::WindowManagement,
            Self::PrivacySecurity => SettingsText::PrivacySecurity,
            Self::Accessibility => SettingsText::Accessibility,
            Self::About => SettingsText::About,
        };
        text.resolve(locale)
    }
}

/// Navigation state for the native System Settings surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemSettings {
    open: bool,
    category: SettingsCategory,
    locale: Locale,
}

impl Default for SystemSettings {
    fn default() -> Self {
        Self {
            open: false,
            category: SettingsCategory::General,
            locale: Locale::from_environment(),
        }
    }
}

impl SystemSettings {
    /// Returns the locale choices exposed by the shared Human Interfaces registry.
    pub const fn supported_locales() -> &'static [Locale] {
        &Locale::SUPPORTED
    }

    /// Returns the active locale's native display name for a language picker.
    pub const fn locale_display_name(&self) -> &'static str {
        self.locale.native_name()
    }

    /// Returns the bundled flag asset key for the active locale.
    pub const fn locale_flag_asset_name(&self) -> &'static str {
        self.locale.flag_asset_name()
    }

    /// Returns whether the System Settings surface is requested.
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// Returns the active interface language.
    pub const fn locale(&self) -> Locale {
        self.locale
    }

    /// Changes the interface language preference.
    pub fn set_locale(&mut self, locale: Locale) {
        self.locale = locale;
    }

    /// Returns the currently selected settings section.
    pub const fn category(&self) -> SettingsCategory {
        self.category
    }

    /// Opens Settings at its last selected section.
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Opens Settings directly at the requested section.
    pub fn open_category(&mut self, category: SettingsCategory) {
        self.category = category;
        self.open = true;
    }

    /// Selects a section while keeping Settings open.
    pub fn select_category(&mut self, category: SettingsCategory) {
        if self.open {
            self.category = category;
        }
    }

    /// Closes Settings without discarding the user's current section.
    pub fn close(&mut self) {
        self.open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_picker_uses_the_shared_supported_locale_registry() {
        let mut settings = SystemSettings::default();
        settings.set_locale(Locale::EnglishUnitedStates);
        assert_eq!(SystemSettings::supported_locales().len(), 7);
        assert_eq!(settings.locale_display_name(), "English (United States)");
        assert_eq!(settings.locale_flag_asset_name(), "us");
    }

    #[test]
    fn every_settings_category_round_trips_through_the_desktop_api() {
        for category in [
            SettingsCategory::General,
            SettingsCategory::Appearance,
            SettingsCategory::DisplayVideo,
            SettingsCategory::Network,
            SettingsCategory::BluetoothDevices,
            SettingsCategory::Sound,
            SettingsCategory::Power,
            SettingsCategory::Keyboard,
            SettingsCategory::Pointing,
            SettingsCategory::WindowManagement,
            SettingsCategory::PrivacySecurity,
            SettingsCategory::Accessibility,
            SettingsCategory::About,
        ] {
            assert_eq!(
                SettingsCategory::from_api_section(category.api_section()),
                category
            );
        }
    }

    #[test]
    fn changing_locale_does_not_change_the_selected_settings_category() {
        let mut settings = SystemSettings::default();
        settings.open_category(SettingsCategory::Keyboard);
        settings.set_locale(Locale::Italian);
        assert_eq!(settings.locale(), Locale::Italian);
        assert_eq!(settings.category(), SettingsCategory::Keyboard);
    }
}
