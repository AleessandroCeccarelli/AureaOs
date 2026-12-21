// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! buttons operations for pointing devices.

use super::*;

impl PointerManager {
    /// Records an auxiliary mouse button only after libinput reports it.
    pub fn record_observed_auxiliary_button(
        &mut self,
        device: InputDeviceId,
        physical: u32,
    ) -> bool {
        use aurea_desktop_api::input::InputDeviceKind;
        if !(0x113..=0x11f).contains(&physical)
            || !self
                .devices
                .device(device)
                .is_some_and(|descriptor| descriptor.kind == InputDeviceKind::Mouse)
        {
            return false;
        }
        self.observed_auxiliary_buttons
            .entry(device)
            .or_default()
            .insert(physical)
    }

    /// Returns auxiliary button codes observed from this connected mouse.
    pub fn observed_auxiliary_buttons(&self, device: InputDeviceId) -> Vec<u32> {
        let mut buttons = self
            .observed_auxiliary_buttons
            .get(&device)
            .map(|buttons| buttons.iter().copied().collect::<Vec<_>>())
            .unwrap_or_default();
        buttons.sort_unstable();
        buttons
    }

    /// Sets an auxiliary button mapping for a connected mouse.
    pub fn set_button_mapping(
        &mut self,
        device: InputDeviceId,
        mapping: aurea_desktop_api::input::PointerButtonMapping,
    ) -> bool {
        use aurea_desktop_api::input::InputDeviceKind;
        if !self
            .devices
            .device(device)
            .is_some_and(|descriptor| descriptor.kind == InputDeviceKind::Mouse)
            || !self
                .observed_auxiliary_buttons
                .get(&device)
                .is_some_and(|buttons| buttons.contains(&mapping.physical_code()))
        {
            // Settings may configure only controls this physical mouse has
            // actually reported; never persist guessed/vendor-specific codes.
            return false;
        }
        if let Some(identity) = self
            .devices
            .device(device)
            .and_then(|descriptor| descriptor.persistent_id)
            && let Err(error) = self.persistent_button_mappings.set(
                identity,
                mapping.physical_code(),
                mapping.action(),
            )
        {
            tracing::warn!(device_id = device.0, %error, "Could not persist mouse button mapping");
            return false;
        }
        self.button_mappings
            .insert((device, mapping.physical_code()), mapping.action());
        true
    }

    /// Returns the configured action for one observed auxiliary button.
    pub fn button_mapping_action(
        &self,
        device: InputDeviceId,
        physical: u32,
    ) -> aurea_desktop_api::input::PointerButtonAction {
        self.button_mappings
            .get(&(device, physical))
            .copied()
            .unwrap_or_default()
    }

    /// Resolves an event and latches its mapping until the matching physical release.
    /// `None` means the configured action intentionally suppresses the event.
    pub fn resolve_button_event(
        &mut self,
        device: InputDeviceId,
        physical: u32,
        pressed: bool,
    ) -> Option<u32> {
        let key = (device, physical);
        if pressed {
            // A repeated press must not change the logical button halfway
            // through a physical hold if settings are updated in the meantime.
            if let Some(mapped) = self.latched_button_mappings.get(&key) {
                return *mapped;
            }
            let action = self.button_mappings.get(&key).copied().unwrap_or_default();
            let mapped = match action {
                aurea_desktop_api::input::PointerButtonAction::PassThrough => Some(physical),
                aurea_desktop_api::input::PointerButtonAction::Primary => Some(0x110),
                aurea_desktop_api::input::PointerButtonAction::Secondary => Some(0x111),
                aurea_desktop_api::input::PointerButtonAction::Middle => Some(0x112),
                aurea_desktop_api::input::PointerButtonAction::Back => Some(0x116),
                aurea_desktop_api::input::PointerButtonAction::Forward => Some(0x115),
                aurea_desktop_api::input::PointerButtonAction::Disabled => None,
            };
            self.latched_button_mappings.insert(key, mapped);
            mapped
        } else {
            // Only release a button whose press was observed and latched.
            // An unmatched release must never synthesize a seat event.
            self.latched_button_mappings.remove(&key).flatten()
        }
    }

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

    /// Tracks a mapped logical button by its originating physical button.
    /// Multiple physical buttons may share one logical seat button; only the
    /// first press and final release are emitted to Wayland.
    pub fn update_physical_button(
        &mut self,
        device: InputDeviceId,
        physical: u32,
        _logical: u32,
        pressed: bool,
    ) -> bool {
        let was_held = self.physical_pressed_buttons.values().any(|button| *button == logical)
            || self.pressed_buttons.values().any(|buttons| buttons.contains(&logical));
        let key = (device, physical);
        if pressed {
            if self.physical_pressed_buttons.contains_key(&key) {
                return false;
            }
            self.physical_pressed_buttons.insert(key, logical);
            !was_held
        } else {
            let Some(previous) = self.physical_pressed_buttons.remove(&key) else {
                return false;
            };
            // The press-time mapping stored above is authoritative. Even
            // if a caller supplies a different mapping on release, retire the
            // original seat button instead of leaving it logically stuck.
            !self.physical_pressed_buttons.values().any(|button| *button == previous)
                && !self.pressed_buttons.values().any(|buttons| buttons.contains(&previous))
        }
    }

    /// Removes a device's held buttons and returns only seat buttons no other
    /// connected device still holds.
    pub fn take_buttons_released_by_device(&mut self, device: InputDeviceId) -> Vec<u32> {
        let mut removed = self.pressed_buttons.remove(&device).unwrap_or_default();
        let physical = self.physical_pressed_buttons.keys()
            .filter(|(owner, _)| *owner == device).copied().collect::<Vec<_>>();
        for key in physical {
            if let Some(button) = self.physical_pressed_buttons.remove(&key) {
                removed.insert(button);
            }
        }
        let mut released = removed.into_iter().filter(|button| {
            !self.pressed_buttons.values().any(|buttons| buttons.contains(button))
                && !self.physical_pressed_buttons.values().any(|held| held == button)
        }).collect::<Vec<_>>();
        released.sort_unstable();
        released
    }
}
