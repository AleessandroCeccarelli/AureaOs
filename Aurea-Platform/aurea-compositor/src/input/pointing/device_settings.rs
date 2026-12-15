// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-device preferences for physical pointing hardware.

use std::collections::HashMap;

use aurea_desktop_api::input::{
    InputDeviceId, InputDeviceKind, InputDeviceProvider, PointerSettings, TouchpadSettings,
};

/// Owns overrides independently from the compositor's protocol state.
#[derive(Default)]
pub struct PointingDeviceSettings {
    pointers: HashMap<InputDeviceId, PointerSettings>,
    touchpads: HashMap<InputDeviceId, TouchpadSettings>,
}

impl PointingDeviceSettings {
    pub fn pointer(&self, id: InputDeviceId, fallback: PointerSettings) -> PointerSettings {
        self.pointers.get(&id).copied().unwrap_or(fallback)
    }

    pub fn set_pointer(
        &mut self,
        provider: &impl InputDeviceProvider,
        id: InputDeviceId,
        settings: PointerSettings,
    ) -> bool {
        if !provider
            .device(id)
            .is_some_and(|device| device.kind == InputDeviceKind::Mouse)
        {
            return false;
        }
        self.pointers.insert(id, settings);
        true
    }

    pub fn touchpad(&self, id: InputDeviceId) -> TouchpadSettings {
        self.touchpads.get(&id).copied().unwrap_or_default()
    }

    pub fn set_touchpad(
        &mut self,
        provider: &impl InputDeviceProvider,
        id: InputDeviceId,
        settings: TouchpadSettings,
    ) -> bool {
        if !provider
            .device(id)
            .is_some_and(|device| device.kind == InputDeviceKind::Touchpad)
        {
            return false;
        }
        self.touchpads.insert(id, settings);
        true
    }

    /// Removes overrides that are no longer valid after a device is reclassified.
    pub fn reconcile_kind(&mut self, id: InputDeviceId, kind: InputDeviceKind) {
        if kind != InputDeviceKind::Mouse {
            self.pointers.remove(&id);
        }
        if kind != InputDeviceKind::Touchpad {
            self.touchpads.remove(&id);
        }
    }

    pub fn remove(&mut self, id: InputDeviceId) {
        self.pointers.remove(&id);
        self.touchpads.remove(&id);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/device_settings_tests.rs"]
mod tests;
