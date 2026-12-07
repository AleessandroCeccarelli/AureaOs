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
    KeyboardMouseTouchpad,
    WindowManagement,
    PrivacySecurity,
    Accessibility,
    About,
}

impl SettingsCategory {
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
            Self::KeyboardMouseTouchpad => SettingsText::KeyboardMouseTouchpad,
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

