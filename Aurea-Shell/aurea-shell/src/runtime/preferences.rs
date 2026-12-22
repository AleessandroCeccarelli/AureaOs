// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! preferences responsibilities for the Shell runtime.

use super::*;

impl ShellRuntime {
    /// Attaches the session's shared AureaOS keyboard layout manager.
    pub fn attach_keyboard_layout_manager(
        &mut self,
        manager: std::sync::Arc<dyn aurea_desktop_api::input::keyboard::KeyboardLayoutManager>,
    ) {
        self.keyboard_layout_manager = Some(manager);
    }

    /// Lists layouts validated against the platform's installed XKB catalogue.
    pub fn available_keyboard_layouts(
        &self,
    ) -> Vec<aurea_desktop_api::input::keyboard::KeyboardLayoutInfo> {
        self.keyboard_layout_manager
            .as_ref()
            .map(|manager| manager.available_layouts())
            .unwrap_or_default()
    }

    /// Returns the current service selection, if the provider is available.
    pub fn active_keyboard_layout(
        &self,
    ) -> Option<aurea_desktop_api::input::keyboard::KeyboardLayoutSelection> {
        self.keyboard_layout_manager.as_ref().map(|manager| manager.active_selection())
    }

    /// Requests a validated layout change and persists the accepted selection.
    ///
    /// The compositor consumes the manager's notification on its own event
    /// thread. A successful return means the manager accepted the selection;
    /// compositor application remains asynchronous.
    pub fn select_keyboard_layout(
        &self,
        layout: aurea_desktop_api::input::keyboard::KeyboardLayoutId,
    ) -> Result<(), String> {
        let manager = self.keyboard_layout_manager.as_ref()
            .ok_or_else(|| "keyboard layout service unavailable".to_owned())?;
        manager.select_layout(layout.clone())
            .map_err(|error| format!("keyboard layout selection rejected: {error:?}"))?;
        crate::keyboard_layout_store::KeyboardLayoutStore::new()
            .and_then(|store| store.save(&layout))
            .map_err(|error| format!("layout accepted but preference could not be saved: {error}"))
    }

    pub fn set_trash_contents(&mut self, state: crate::desktop::TrashContentsState) {
        self.desktop.set_trash_contents(state);
    }

    /// Applies and persists a user-selected interface language.
    ///
    /// This is the stable Shell entry point for the future macOS-style Settings
    /// language control. It deliberately does not touch keyboard layout state.
    pub fn set_locale_preference(&mut self, locale: Locale) -> std::io::Result<()> {
        LocalePreferencesStore::new()?.save(locale)?;
        self.desktop.settings.set_locale(locale);
        self.active_locale.set(locale.language_tag());
        Ok(())
    }

    /// Applies a locale received from a semantic desktop interaction.
    ///
    /// This small boundary is also the future Settings-panel integration point.
    pub fn apply_locale_tag(&mut self, language_tag: &str) -> Result<(), String> {
        let locale = Locale::from_language_tag(language_tag);
        if locale.language_tag() != language_tag {
            return Err(format!("unsupported AureaOS locale: {language_tag}"));
        }
        self.set_locale_preference(locale)
            .map_err(|error| format!("unable to persist locale preference: {error}"))
    }

    /// Returns the current desktop presentation state.
    pub fn desktop_state(&self) -> &DesktopState {
        &self.desktop
    }

    /// Returns mutable desktop presentation state.
    ///
    /// Call update_night_light after changing Night Light preferences.
    pub fn desktop_state_mut(&mut self) -> &mut DesktopState {
        &mut self.desktop
    }

    /// Closes any transient desktop surface currently requested.
    pub fn dismiss_desktop_panel(&mut self) {
        self.desktop.panels.close();
    }

    /// Returns the current runtime state.
    pub fn state(&self) -> ShellState {
        self.lifecycle.state()
    }

    /// Returns the current desktop session state.
    pub fn session_state(&self) -> SessionState {
        self.session.state()
    }
}
