// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! preferences responsibilities for the Shell runtime.

use super::*;

impl ShellRuntime {
    /// Attaches the session-wide global shortcut registry shared with the compositor.
    pub fn attach_keyboard_shortcut_settings_controller(
        &mut self,
        controller: aurea_desktop_api::input::keyboard::KeyboardShortcutSettingsController,
    ) {
        self.keyboard_shortcuts = Some(controller);
    }

    /// Returns the current global shortcut catalogue for the Keyboard Settings page.
    pub fn keyboard_shortcut_settings(
        &self,
    ) -> Option<aurea_desktop_api::input::keyboard::KeyboardShortcutSettingsSnapshot> {
        self.keyboard_shortcuts
            .as_ref()
            .map(|controller| controller.snapshot())
    }

    /// Changes one global shortcut after the shared controller validates conflicts.
    pub fn set_keyboard_shortcut_binding(
        &self,
        id: &aurea_desktop_api::input::keyboard::KeyboardShortcutId,
        binding: aurea_desktop_api::input::keyboard::KeyboardShortcutBinding,
    ) -> Result<u64, aurea_desktop_api::input::keyboard::KeyboardShortcutEditError> {
        self.keyboard_shortcuts
            .as_ref()
            .ok_or(aurea_desktop_api::input::keyboard::KeyboardShortcutEditError::UnknownShortcut)?
            .set_binding(id, binding)
    }

    /// Disables one configurable global shortcut.
    pub fn disable_keyboard_shortcut(
        &self,
        id: &aurea_desktop_api::input::keyboard::KeyboardShortcutId,
    ) -> Result<u64, aurea_desktop_api::input::keyboard::KeyboardShortcutEditError> {
        self.keyboard_shortcuts
            .as_ref()
            .ok_or(aurea_desktop_api::input::keyboard::KeyboardShortcutEditError::UnknownShortcut)?
            .disable(id)
    }

    /// Restores one global shortcut to its system default.
    pub fn reset_keyboard_shortcut(
        &self,
        id: &aurea_desktop_api::input::keyboard::KeyboardShortcutId,
    ) -> Result<u64, aurea_desktop_api::input::keyboard::KeyboardShortcutEditError> {
        self.keyboard_shortcuts
            .as_ref()
            .ok_or(aurea_desktop_api::input::keyboard::KeyboardShortcutEditError::UnknownShortcut)?
            .reset(id)
    }

    /// Restores every configurable global shortcut to its system default.
    pub fn reset_all_keyboard_shortcuts(
        &self,
    ) -> Result<u64, aurea_desktop_api::input::keyboard::KeyboardShortcutEditError> {
        self.keyboard_shortcuts
            .as_ref()
            .ok_or(aurea_desktop_api::input::keyboard::KeyboardShortcutEditError::UnknownShortcut)?
            .reset_all()
    }

    /// Attaches the session's shared AureaOS keyboard layout manager.
    pub fn attach_keyboard_layout_manager(
        &mut self,
        manager: std::sync::Arc<dyn aurea_desktop_api::input::keyboard::KeyboardLayoutManager>,
    ) {
        self.keyboard_layout_results = Some(manager.subscribe_results());
        self.keyboard_layout_manager = Some(manager);
    }

    /// Persists only layout changes confirmed by the compositor.
    pub(crate) fn poll_keyboard_layout_results(&mut self) {
        let mut disconnected = false;
        if let Some(receiver) = self.keyboard_layout_results.as_ref() {
            loop {
                match receiver.try_recv() {
                    Ok(result) if result.result.is_ok() => {
                        if let Err(error) =
                            KeyboardLayoutStore::new().and_then(|store| store.save(&result.layout))
                        {
                            eprintln!(
                                "AureaOS: keyboard layout applied but preference could not be saved: {error}"
                            );
                        }
                    }
                    Ok(result) => {
                        eprintln!(
                            "AureaOS: keyboard layout {} was rejected by the compositor: {:?}",
                            result.layout.layout(),
                            result.result
                        );
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected {
            self.keyboard_layout_results = None;
        }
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
        self.keyboard_layout_manager
            .as_ref()
            .map(|manager| manager.active_selection())
    }

    /// Returns requests currently awaiting compositor application.
    pub fn pending_keyboard_layouts(
        &self,
    ) -> Vec<aurea_desktop_api::input::keyboard::KeyboardLayoutId> {
        self.keyboard_layout_manager
            .as_ref()
            .map(|manager| manager.pending_layouts())
            .unwrap_or_default()
    }

    /// Returns non-binding layout suggestions for the current system locale.
    pub fn suggested_keyboard_layouts(
        &self,
    ) -> Vec<aurea_desktop_api::input::keyboard::KeyboardLayoutSuggestion> {
        self.keyboard_layout_manager
            .as_ref()
            .map(|manager| {
                let locale = self.active_locale.snapshot();
                manager.suggested_layouts(Some(&locale))
            })
            .unwrap_or_default()
    }

    /// Queues a validated layout change for the compositor.
    ///
    /// This method deliberately does not persist the requested layout: the
    /// current manager contract reports acceptance before the compositor has
    /// applied the keymap. Persistence is deferred until an explicit compositor
    /// acknowledgement is available, preventing a failed change from becoming
    /// the next session's startup preference.
    pub fn select_keyboard_layout(
        &self,
        layout: aurea_desktop_api::input::keyboard::KeyboardLayoutId,
    ) -> Result<(), String> {
        let manager = self
            .keyboard_layout_manager
            .as_ref()
            .ok_or_else(|| "keyboard layout service unavailable".to_owned())?;
        manager
            .select_layout(layout)
            .map_err(|error| format!("keyboard layout selection rejected: {error:?}"))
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
