// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral policy and runtime preferences for physical mice.

use std::collections::HashMap;

use aurea_desktop_api::input::{
    InputDeviceId, InputDeviceKind, InputDeviceProvider, PointerSettings,
};

/// Owns per-device mouse preferences independently from compositor protocols.
///
/// Durable persistence and live libinput application remain adapters outside
/// this crate. This service owns the validated runtime profile associated with
/// each connected mouse and never stores backend handles.
#[derive(Default)]
pub struct MouseManager {
    settings: HashMap<InputDeviceId, PointerSettings>,
}

impl MouseManager {
    /// Returns the active profile, or the supplied desktop default.
    pub fn settings(&self, device: InputDeviceId, fallback: PointerSettings) -> PointerSettings {
        self.settings.get(&device).copied().unwrap_or(fallback)
    }

    /// Sets a profile only for a currently registered mouse.
    pub fn set_settings(
        &mut self,
        provider: &impl InputDeviceProvider,
        device: InputDeviceId,
        settings: PointerSettings,
    ) -> bool {
        if !provider
            .device(device)
            .is_some_and(|descriptor| descriptor.kind == InputDeviceKind::Mouse)
        {
            return false;
        }
        self.settings.insert(device, settings);
        true
    }

    /// Drops runtime preferences when a device changes class.
    pub fn reconcile_kind(&mut self, device: InputDeviceId, kind: InputDeviceKind) {
        if kind != InputDeviceKind::Mouse {
            self.settings.remove(&device);
        }
    }

    /// Removes all runtime state for a disconnected or replaced mouse.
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
#[path = "../tests/unit/mouse_tests.rs"]
mod tests;
