// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! inventory operations for pointing devices.

use super::*;

impl PointerManager {
    /// Registers or refreshes a discovered pointing device.
    pub(crate) fn connect(&mut self, descriptor: InputDeviceDescriptor) -> bool {
        let id = descriptor.id;
        let kind = descriptor.kind;
        let persistent_id = descriptor.persistent_id.clone();
        if !self.devices.connect(descriptor) {
            return false;
        }
        self.settings.reconcile_kind(id, kind);
        if let Some(identity) = persistent_id {
            if kind == aurea_desktop_api::input::InputDeviceKind::Mouse {
                if let Some(profile) = self.persistent_pointers.get(&identity) {
                    self.settings.set_pointer(&self.devices, id, profile);
                }
                if let Some(mappings) = self.persistent_button_mappings.get(&identity) {
                    for (code, action) in mappings {
                        self.button_mappings.insert((id, *code), *action);
                    }
                }
            }
            if kind == aurea_desktop_api::input::InputDeviceKind::Touchpad
                && let Some(profile) = self.persistent_touchpads.get(&identity)
            {
                self.settings.set_touchpad(&self.devices, id, profile);
            }
            if kind == aurea_desktop_api::input::InputDeviceKind::Touchpad
                && let Some(profile) = self.persistent_gestures.get(&identity)
            {
                self.session_gestures.insert(id, profile);
            }
        }
        true
    }

    /// Removes a device after the compositor has synthesized protocol releases.
    pub(crate) fn disconnect(&mut self, device: InputDeviceId) -> bool {
        self.settings.remove(device);
        self.session_gestures.remove(&device);
        self.session_pens.remove(&device);
        self.pressed_buttons.remove(&device);
        self.physical_pressed_buttons
            .retain(|(owner, _), _| *owner != device);
        self.button_mappings
            .retain(|(mapped_device, _), _| *mapped_device != device);
        self.latched_button_mappings
            .retain(|(mapped_device, _), _| *mapped_device != device);
        self.observed_auxiliary_buttons.remove(&device);
        self.devices.disconnect(device)
    }
}
