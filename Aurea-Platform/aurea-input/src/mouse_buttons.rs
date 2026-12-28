// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral mouse button discovery, mapping and held-state tracking.

use aurea_desktop_api::input::{
    InputDeviceId, InputDeviceKind, InputDeviceProvider, PointerButtonAction,
};
use std::collections::{HashMap, HashSet};

/// Owns physical mouse-button state independently from compositor protocol delivery.
#[derive(Debug, Default)]
pub struct MouseButtonManager {
    observed: HashMap<InputDeviceId, HashSet<u32>>,
    mappings: HashMap<(InputDeviceId, u32), PointerButtonAction>,
    latched: HashMap<(InputDeviceId, u32), Option<u32>>,
    pressed: HashMap<InputDeviceId, HashSet<u32>>,
    physical_pressed: HashMap<(InputDeviceId, u32), u32>,
}

impl MouseButtonManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn observe(
        &mut self,
        provider: &impl InputDeviceProvider,
        device: InputDeviceId,
        physical: u32,
    ) -> bool {
        if !(0x113..=0x117).contains(&physical)
            || !provider
                .device(device)
                .is_some_and(|d| d.kind == InputDeviceKind::Mouse)
        {
            return false;
        }
        self.observed.entry(device).or_default().insert(physical)
    }

    pub fn observed(&self, device: InputDeviceId) -> Vec<u32> {
        let mut values = self
            .observed
            .get(&device)
            .map(|v| v.iter().copied().collect::<Vec<_>>())
            .unwrap_or_default();
        values.sort_unstable();
        values
    }

    pub fn can_map(&self, device: InputDeviceId, physical: u32) -> bool {
        self.observed
            .get(&device)
            .is_some_and(|buttons| buttons.contains(&physical))
    }

    /// Assigns an action only to an auxiliary button observed on this device.
    pub fn set_mapping(
        &mut self,
        device: InputDeviceId,
        physical: u32,
        action: PointerButtonAction,
    ) -> bool {
        if !(0x113..=0x117).contains(&physical) || !self.can_map(device, physical) {
            return false;
        }
        self.mappings.insert((device, physical), action);
        true
    }

    pub fn mapping(&self, device: InputDeviceId, physical: u32) -> PointerButtonAction {
        self.mappings
            .get(&(device, physical))
            .copied()
            .unwrap_or_default()
    }

    pub fn resolve(&mut self, device: InputDeviceId, physical: u32, pressed: bool) -> Option<u32> {
        let key = (device, physical);
        if pressed {
            if let Some(mapped) = self.latched.get(&key) {
                return *mapped;
            }
            let mapped = match self.mapping(device, physical) {
                PointerButtonAction::PassThrough => Some(physical),
                PointerButtonAction::Primary => Some(0x110),
                PointerButtonAction::Secondary => Some(0x111),
                PointerButtonAction::Middle => Some(0x112),
                PointerButtonAction::Back => Some(0x116),
                PointerButtonAction::Forward => Some(0x115),
                PointerButtonAction::Disabled => None,
            };
            self.latched.insert(key, mapped);
            mapped
        } else {
            self.latched.remove(&key).flatten()
        }
    }

    pub fn update_button(&mut self, device: InputDeviceId, button: u32, pressed: bool) -> bool {
        let was_pressed = self
            .pressed
            .values()
            .any(|buttons| buttons.contains(&button));
        if pressed {
            self.pressed.entry(device).or_default().insert(button) && !was_pressed
        } else {
            let removed = if let Some(buttons) = self.pressed.get_mut(&device) {
                let removed = buttons.remove(&button);
                if buttons.is_empty() {
                    self.pressed.remove(&device);
                }
                removed
            } else {
                false
            };
            removed
                && !self
                    .pressed
                    .values()
                    .any(|buttons| buttons.contains(&button))
        }
    }

    pub fn update_physical(
        &mut self,
        device: InputDeviceId,
        physical: u32,
        logical: u32,
        pressed: bool,
    ) -> bool {
        let was_held = self
            .physical_pressed
            .values()
            .any(|button| *button == logical)
            || self
                .pressed
                .values()
                .any(|buttons| buttons.contains(&logical));
        let key = (device, physical);
        if pressed {
            if self.physical_pressed.contains_key(&key) {
                return false;
            }
            self.physical_pressed.insert(key, logical);
            !was_held
        } else {
            let Some(previous) = self.physical_pressed.remove(&key) else {
                return false;
            };
            !self
                .physical_pressed
                .values()
                .any(|button| *button == previous)
                && !self
                    .pressed
                    .values()
                    .any(|buttons| buttons.contains(&previous))
        }
    }

    pub fn take_released_by_device(&mut self, device: InputDeviceId) -> Vec<u32> {
        let mut removed = self.pressed.remove(&device).unwrap_or_default();
        let keys = self
            .physical_pressed
            .keys()
            .filter(|(owner, _)| *owner == device)
            .copied()
            .collect::<Vec<_>>();
        for key in keys {
            if let Some(button) = self.physical_pressed.remove(&key) {
                removed.insert(button);
            }
        }
        let mut released = removed
            .into_iter()
            .filter(|button| {
                !self
                    .pressed
                    .values()
                    .any(|buttons| buttons.contains(button))
                    && !self.physical_pressed.values().any(|held| held == button)
            })
            .collect::<Vec<_>>();
        released.sort_unstable();
        released
    }

    pub fn remove_device(&mut self, device: InputDeviceId) {
        self.observed.remove(&device);
        self.pressed.remove(&device);
        self.physical_pressed
            .retain(|(owner, _), _| *owner != device);
        self.mappings.retain(|(owner, _), _| *owner != device);
        self.latched.retain(|(owner, _), _| *owner != device);
    }
}

#[cfg(test)]
#[path = "../tests/unit/mouse_buttons_tests.rs"]
mod tests;
