// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-device preferences for touchpad hardware.

use std::collections::HashMap;

use aurea_desktop_api::input::{
    InputDeviceId, InputDeviceKind, InputDeviceProvider, TouchpadSettings,
};

/// Owns touchpad overrides independently from compositor protocol state.
#[derive(Default)]
pub struct PointingDeviceSettings {
    touchpads: HashMap<InputDeviceId, TouchpadSettings>,
}

impl PointingDeviceSettings {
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

    /// Removes overrides that are no longer valid after device reclassification.
    pub fn reconcile_kind(&mut self, id: InputDeviceId, kind: InputDeviceKind) {
        if kind != InputDeviceKind::Touchpad {
            self.touchpads.remove(&id);
        }
    }

    pub fn remove(&mut self, id: InputDeviceId) {
        self.touchpads.remove(&id);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/device_settings_tests.rs"]
mod tests;
