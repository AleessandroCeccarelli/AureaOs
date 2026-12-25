// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backend-neutral state for the Keyboard section of System Settings.
//!
//! This aggregate contains user-facing layout and identification state only.
//! Physical key acquisition and translation belong to AureaOS input services;
//! Wayland resources remain at the protocol boundary.

/// Keyboard preferences and the active guided-identification presentation.
pub(super) struct KeyboardSettingsState {
    /// Active subpage in System Settings > Keyboard.
    pub(super) settings_tab: crate::render::KeyboardSettingsTab,
    /// Immutable keyboard layout catalogue and live physical keyboard inventory.
    pub(super) layout_settings:
        aurea_desktop_api::input::keyboard::KeyboardLayoutSettingsSnapshot,
    /// Shared AureaOS service used to apply explicit layout choices.
    pub(super) layout_manager:
        Option<std::sync::Arc<dyn aurea_desktop_api::input::keyboard::KeyboardLayoutManager>>,
    /// Active guided keyboard-identification prompt, if one is awaiting user input.
    pub(super) identification:
        Option<aurea_desktop_api::input::keyboard::KeyboardIdentificationPresentation>,
}

impl Default for KeyboardSettingsState {
    fn default() -> Self {
        Self {
            settings_tab: crate::render::KeyboardSettingsTab::default(),
            layout_settings: Default::default(),
            layout_manager: None,
            identification: None,
        }
    }
}
