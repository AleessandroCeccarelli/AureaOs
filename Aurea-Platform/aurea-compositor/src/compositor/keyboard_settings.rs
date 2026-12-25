// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard layout, physical keyboard and identification settings operations.
//!
//! This module coordinates Settings-facing state only. Hardware event
//! acquisition and key translation belong to the AureaOS input services.

use std::sync::Arc;

use super::AureaCompositor;

impl AureaCompositor {
    /// Retains the shared manager so Settings can submit explicit layout choices.
    pub(crate) fn attach_keyboard_layout_manager(
        &mut self,
        manager: Arc<dyn aurea_desktop_api::input::keyboard::KeyboardLayoutManager>,
    ) {
        self.keyboard_settings.layout_manager = Some(manager);
    }

    /// Requests a user-selected layout through the AureaOS-owned service.
    pub(crate) fn select_keyboard_layout_from_settings(
        &self,
        layout: aurea_desktop_api::input::keyboard::KeyboardLayoutId,
    ) -> bool {
        self.keyboard_settings.layout_manager
            .as_ref()
            .is_some_and(|manager| manager.select_layout(layout).is_ok())
    }

    /// Publishes the authoritative keyboard layout state for System Settings.
    pub(crate) fn set_keyboard_layout_settings_snapshot(
        &mut self,
        snapshot: aurea_desktop_api::input::keyboard::KeyboardLayoutSettingsSnapshot,
    ) {
        let mut snapshot = snapshot;
        snapshot.page = self.keyboard_settings.layout_settings.page;
        snapshot.search_query = self.keyboard_settings.layout_settings.search_query.clone();
        snapshot.physical_geometry = self.keyboard_settings.layout_settings.physical_geometry;
        snapshot.physical_keyboards = self.keyboard_settings.layout_settings.physical_keyboards.clone();
        snapshot.selected_physical_keyboard =
            self.keyboard_settings.layout_settings.selected_physical_keyboard;
        self.keyboard_settings.layout_settings = snapshot;
        self.request_all_output_frames();
    }

    /// Registers a connected keyboard without assuming its physical geometry.
    pub(crate) fn register_physical_keyboard(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        name: String,
        geometry: Option<aurea_desktop_api::input::keyboard::KeyboardGeometry>,
        identity: Option<String>,
    ) {
        if let Some(identity) = identity {
            self.keyboard.device_identities.insert(device, identity);
        }
        let keyboards = &mut self.keyboard_settings.layout_settings.physical_keyboards;
        keyboards.retain(|keyboard| keyboard.device != device);
        keyboards.push(aurea_desktop_api::input::keyboard::PhysicalKeyboardInfo {
            device,
            name,
            geometry,
        });
        if self
            .keyboard_settings.layout_settings
            .selected_physical_keyboard
            .is_none()
        {
            self.keyboard_settings.layout_settings.selected_physical_keyboard = Some(device);
        }
        self.request_all_output_frames();
    }

    /// Selects one connected keyboard as the target of the physical preview.
    pub(crate) fn select_physical_keyboard(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) {
        if self
            .keyboard_settings.layout_settings
            .physical_keyboards
            .iter()
            .any(|keyboard| keyboard.device == device)
        {
            self.keyboard_settings.layout_settings.selected_physical_keyboard = Some(device);
            self.request_all_output_frames();
        }
    }

    /// Updates one connected keyboard after identification or preference restore.
    pub(crate) fn update_physical_keyboard_geometry(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        geometry: aurea_desktop_api::input::keyboard::KeyboardGeometry,
    ) {
        if geometry == aurea_desktop_api::input::keyboard::KeyboardGeometry::Unknown {
            return;
        }
        if let Some(keyboard) = self
            .keyboard_settings.layout_settings
            .physical_keyboards
            .iter_mut()
            .find(|keyboard| keyboard.device == device)
        {
            keyboard.geometry = Some(geometry);
        }
        self.keyboard_settings.layout_settings.physical_geometry = Some(geometry);
        self.request_all_output_frames();
    }

    /// Applies a manually selected physical geometry to one connected keyboard
    /// and persists it under that device's stable privacy-preserving identity.
    pub(crate) fn set_physical_keyboard_geometry(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        geometry: aurea_desktop_api::input::keyboard::KeyboardGeometry,
    ) -> bool {
        if geometry == aurea_desktop_api::input::keyboard::KeyboardGeometry::Unknown {
            return false;
        }
        if !self
            .keyboard_settings.layout_settings
            .physical_keyboards
            .iter()
            .any(|keyboard| keyboard.device == device)
        {
            return false;
        }
        if let Some(identity) = self.keyboard.device_identities.get(&device).cloned() {
            if let Err(error) = self.keyboard.geometry_store.set(identity, geometry) {
                tracing::warn!(device_id = device.0, %error, "Could not persist manually selected keyboard geometry");
                return false;
            }
        } else {
            // Some virtual or privacy-restricted devices expose no stable identity.
            // Honour the user's choice for this connection without inventing one.
            tracing::debug!(
                device_id = device.0,
                "Manual keyboard geometry applies to this session only; no stable identity is available"
            );
        }
        self.update_physical_keyboard_geometry(device, geometry);
        true
    }

    /// Removes a disconnected keyboard from the live Settings inventory.
    pub(crate) fn unregister_physical_keyboard(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) {
        self.keyboard_settings.layout_settings
            .physical_keyboards
            .retain(|keyboard| keyboard.device != device);
        self.keyboard.device_identities.remove(&device);
        if self.keyboard_settings.layout_settings.selected_physical_keyboard == Some(device) {
            self.keyboard_settings.layout_settings.selected_physical_keyboard = self
                .keyboard_settings.layout_settings
                .physical_keyboards
                .first()
                .map(|keyboard| keyboard.device);
        }
        self.request_all_output_frames();
    }

    /// Returns the physical keyboard currently addressed by the visible identification prompt.
    pub(crate) fn keyboard_identification_device(
        &self,
    ) -> Option<aurea_desktop_api::input::InputDeviceId> {
        self.keyboard_settings.identification
            .as_ref()
            .map(|presentation| presentation.prompt.device)
    }

    /// Publishes or dismisses the active keyboard-identification prompt.
    pub(crate) fn set_keyboard_identification_presentation(
        &mut self,
        presentation: Option<
            aurea_desktop_api::input::keyboard::KeyboardIdentificationPresentation,
        >,
    ) {
        if self.keyboard_settings.identification != presentation {
            self.keyboard_settings.identification = presentation;
            self.request_all_output_frames();
        }
    }

    /// Dismisses the identification prompt only when it belongs to the
    /// disconnected physical keyboard. Other connected keyboards may own it.
    pub(crate) fn dismiss_keyboard_identification_for(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> bool {
        if self
            .keyboard_settings.identification
            .as_ref()
            .is_some_and(|presentation| presentation.prompt.device == device)
        {
            self.dismiss_keyboard_identification()
        } else {
            false
        }
    }

    /// Opens the keyboard section after guided identification requires
    /// an explicit geometry or layout choice.
    pub(crate) fn open_keyboard_settings(&self) -> bool {
        self.desktop_interactions
            .send(
                aurea_desktop_api::desktop_interaction::DesktopInteraction::OpenSettingsSection {
                    section: aurea_desktop_api::desktop_interaction::SettingsSection::Keyboard,
                },
            )
            .is_ok()
    }

    /// Dismisses the active keyboard-identification prompt without changing
    /// the current software layout or guessing the keyboard's locale.
    pub(crate) fn dismiss_keyboard_identification(&mut self) -> bool {
        if self.keyboard_settings.identification.take().is_some() {
            self.request_all_output_frames();
            true
        } else {
            false
        }
    }

    /// Restores a previously confirmed physical geometry for a stable device identity.
    pub(crate) fn saved_keyboard_geometry(
        &self,
        identity: &str,
    ) -> Option<aurea_desktop_api::input::keyboard::KeyboardGeometry> {
        self.keyboard.geometry_store.get(identity)
    }

    /// Persists a confirmed physical keyboard geometry without storing event codes or serials.
    pub(crate) fn save_keyboard_geometry(
        &mut self,
        identity: String,
        geometry: aurea_desktop_api::input::keyboard::KeyboardGeometry,
    ) -> std::io::Result<()> {
        self.keyboard.geometry_store.set(identity, geometry)
    }

    /// Returns the immutable keyboard layout state captured for Settings.
    pub(crate) fn keyboard_layout_settings_snapshot(
        &self,
    ) -> &aurea_desktop_api::input::keyboard::KeyboardLayoutSettingsSnapshot {
        &self.keyboard_settings.layout_settings
    }

}
