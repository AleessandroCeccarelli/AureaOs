// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! buttons operations for pointing devices.

use super::*;

impl PointerManager {\n    /// Sets an auxiliary button mapping for a connected mouse.\n    pub fn set_button_mapping(\n        &mut self,\n        device: InputDeviceId,\n        mapping: aurea_desktop_api::input::PointerButtonMapping,\n    ) -> bool {\n        use aurea_desktop_api::input::InputDeviceKind;\n        if !self.devices.device(device).is_some_and(|descriptor| descriptor.kind == InputDeviceKind::Mouse) {\n            return false;\n        }\n        self.button_mappings.insert((device, mapping.physical_code()), mapping.action());\n        true\n    }\n\n    /// Resolves an event and latches its mapping until the matching physical release.\n    /// `None` means the configured action intentionally suppresses the event.\n    pub fn resolve_button_event(&mut self, device: InputDeviceId, physical: u32, pressed: bool) -> Option<u32> {\n        let key = (device, physical);\n        if pressed {\n            let action = self.button_mappings.get(&key).copied().unwrap_or_default();\n            let mapped = match action {\n                aurea_desktop_api::input::PointerButtonAction::PassThrough => Some(physical),\n                aurea_desktop_api::input::PointerButtonAction::Primary => Some(0x110),\n                aurea_desktop_api::input::PointerButtonAction::Secondary => Some(0x111),\n                aurea_desktop_api::input::PointerButtonAction::Middle => Some(0x112),\n                aurea_desktop_api::input::PointerButtonAction::Back => Some(0x116),\n                aurea_desktop_api::input::PointerButtonAction::Forward => Some(0x115),\n                aurea_desktop_api::input::PointerButtonAction::Disabled => None,\n            };\n            self.latched_button_mappings.insert(key, mapped);\n            mapped\n        } else {\n            self.latched_button_mappings.remove(&key).unwrap_or(Some(physical))\n        }\n    }\n
    /// Tracks a physical button transition for its originating device.
    /// Updates one physical button and reports whether the shared seat state changed.
    ///
    /// If two devices hold the same button, only the first press and final
    /// release are forwarded to the single Wayland seat pointer.
    pub fn update_button(&mut self, device: InputDeviceId, button: u32, pressed: bool) -> bool {
        let was_pressed = self
            .pressed_buttons
            .values()
            .any(|buttons| buttons.contains(&button));

        if pressed {
            let inserted = self
                .pressed_buttons
                .entry(device)
                .or_default()
                .insert(button);
            inserted && !was_pressed
        } else {
            let removed = if let Some(buttons) = self.pressed_buttons.get_mut(&device) {
                let removed = buttons.remove(&button);
                if buttons.is_empty() {
                    self.pressed_buttons.remove(&device);
                }
                removed
            } else {
                false
            };
            removed
                && !self
                    .pressed_buttons
                    .values()
                    .any(|buttons| buttons.contains(&button))
        }
    }

    /// Removes a device's held buttons and returns only seat buttons no other
    /// connected device still holds.
    pub fn take_buttons_released_by_device(&mut self, device: InputDeviceId) -> Vec<u32> {
        let removed = self.pressed_buttons.remove(&device).unwrap_or_default();
        let mut released = removed
            .into_iter()
            .filter(|button| {
                !self
                    .pressed_buttons
                    .values()
                    .any(|buttons| buttons.contains(button))
            })
            .collect::<Vec<_>>();
        released.sort_unstable();
        released
    }
}
