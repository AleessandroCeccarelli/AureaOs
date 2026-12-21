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
        let previous = self.devices.device(id);
        let identity_changed = previous.as_ref().is_some_and(|registered| {
            registered.kind != kind || registered.persistent_id != persistent_id
        });

        if !self.devices.connect(descriptor) {
            return false;
        }

        // DeviceAdded can refresh an existing sysname after reclassification
        // or a physical-device identity change. Session overrides and button
        // state belong to the previous hardware identity and must not leak
        // into the newly described device.
        if identity_changed {
            self.session_gestures.remove(&id);
            self.session_pens.remove(&id);
            self.pressed_buttons.remove(&id);
            self.physical_pressed_buttons
                .retain(|(owner, _), _| *owner != id);
            self.button_mappings
                .retain(|(mapped_device, _), _| *mapped_device != id);
            self.latched_button_mappings
                .retain(|(mapped_device, _), _| *mapped_device != id);
            self.observed_auxiliary_buttons.remove(&id);
            // Settings overrides are keyed by the runtime device id too;
            // discard the previous identity before loading the new profile.
            self.settings.remove(id);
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
