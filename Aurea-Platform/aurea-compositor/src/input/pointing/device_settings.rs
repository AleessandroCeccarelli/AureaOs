// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compositor compatibility adapter for AureaOS touchpad preferences.

use aurea_desktop_api::input::{
    InputDeviceId, InputDeviceKind, InputDeviceProvider, TouchpadSettings,
};

/// Delegates touchpad policy ownership to the hardware-neutral input service.
#[derive(Default)]
pub struct PointingDeviceSettings {
    touchpads: aurea_input::TouchpadManager,
}

impl PointingDeviceSettings {
    pub fn touchpad(&self, id: InputDeviceId) -> TouchpadSettings {
        self.touchpads.settings(id)
    }

    pub fn set_touchpad(
        &mut self,
        provider: &impl InputDeviceProvider,
        id: InputDeviceId,
        settings: TouchpadSettings,
    ) -> bool {
        self.touchpads.set_settings(provider, id, settings)
    }

    pub fn reconcile_kind(&mut self, id: InputDeviceId, kind: InputDeviceKind) {
        self.touchpads.reconcile_kind(id, kind);
    }

    pub fn remove(&mut self, id: InputDeviceId) {
        self.touchpads.remove_device(id);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/device_settings_tests.rs"]
mod tests;
