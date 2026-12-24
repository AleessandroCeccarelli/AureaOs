// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Mouse button policy and persistence adapter.

use super::*;

impl PointerManager {
    pub fn record_observed_auxiliary_button(
        &mut self,
        device: InputDeviceId,
        physical: u32,
    ) -> bool {
        self.mouse_buttons.observe(&self.devices, device, physical)
    }

    pub fn observed_auxiliary_buttons(&self, device: InputDeviceId) -> Vec<u32> {
        self.mouse_buttons.observed(device)
    }

    pub fn set_button_mapping(
        &mut self,
        device: InputDeviceId,
        mapping: aurea_desktop_api::input::PointerButtonMapping,
    ) -> bool {
        use aurea_desktop_api::input::InputDeviceKind;
        let Some(descriptor) = self.devices.device(device) else {
            return false;
        };
        if descriptor.kind != InputDeviceKind::Mouse
            || !self.mouse_buttons.can_map(device, mapping.physical_code())
        {
            return false;
        }
        if let Some(identity) = descriptor.persistent_id
            && let Err(error) = self.persistent_button_mappings.set(
                identity,
                mapping.physical_code(),
                mapping.action(),
            )
        {
            tracing::warn!(device_id = device.0, %error, "Could not persist mouse button mapping");
            return false;
        }
        self.mouse_buttons
            .set_mapping(device, mapping.physical_code(), mapping.action());
        true
    }

    pub fn button_mapping_action(
        &self,
        device: InputDeviceId,
        physical: u32,
    ) -> aurea_desktop_api::input::PointerButtonAction {
        self.mouse_buttons.mapping(device, physical)
    }

    pub fn resolve_button_event(
        &mut self,
        device: InputDeviceId,
        physical: u32,
        pressed: bool,
    ) -> Option<u32> {
        self.mouse_buttons.resolve(device, physical, pressed)
    }

    pub fn update_button(&mut self, device: InputDeviceId, button: u32, pressed: bool) -> bool {
        self.mouse_buttons.update_button(device, button, pressed)
    }

    pub fn update_physical_button(
        &mut self,
        device: InputDeviceId,
        physical: u32,
        logical: u32,
        pressed: bool,
    ) -> bool {
        self.mouse_buttons
            .update_physical(device, physical, logical, pressed)
    }

    pub fn take_buttons_released_by_device(&mut self, device: InputDeviceId) -> Vec<u32> {
        self.mouse_buttons.take_released_by_device(device)
    }
}
