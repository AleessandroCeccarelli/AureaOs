// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral per-device touchpad preferences.

use std::collections::HashMap;

use aurea_desktop_api::input::{
    InputDeviceId, InputDeviceKind, InputDeviceProvider, TouchpadSettings,
};

/// Owns session-scoped touchpad preferences independently from compositor and
/// libinput state. Durable persistence and hardware application remain adapters.
#[derive(Default)]
pub struct TouchpadManager {
    settings: HashMap<InputDeviceId, TouchpadSettings>,
}

impl TouchpadManager {
    /// Returns the active device profile or the AureaOS default.
    pub fn settings(&self, device: InputDeviceId) -> TouchpadSettings {
        self.settings.get(&device).copied().unwrap_or_default()
    }

    /// Sets a profile only for a currently registered touchpad.
    pub fn set_settings(
        &mut self,
        provider: &impl InputDeviceProvider,
        device: InputDeviceId,
        settings: TouchpadSettings,
    ) -> bool {
        if !provider
            .device(device)
            .is_some_and(|descriptor| descriptor.kind == InputDeviceKind::Touchpad)
        {
            return false;
        }
        self.settings.insert(device, settings);
        true
    }

    /// Removes preferences when a device is reclassified.
    pub fn reconcile_kind(&mut self, device: InputDeviceId, kind: InputDeviceKind) {
        if kind != InputDeviceKind::Touchpad {
            self.settings.remove(&device);
        }
    }

    /// Removes all runtime preferences for a disconnected or replaced device.
    pub fn remove_device(&mut self, device: InputDeviceId) -> bool {
        self.settings.remove(&device).is_some()
    }

    pub fn len(&self) -> usize {
        self.settings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.settings.is_empty()
    }
}

#[cfg(test)]
#[path = "../tests/unit/touchpad_tests.rs"]
mod tests;
