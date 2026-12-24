// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral per-device touchpad preferences.

use std::collections::HashMap;

use aurea_desktop_api::input::{
    InputDeviceId, InputDeviceKind, InputDeviceProvider, TouchpadSettings,
};

/// Owns session-scoped touchpad preferences independently from compositor and
/// libinput state. Durable persistence and hardware application remain adapters.
#[derive(Default)]
pub struct TouchpadManager {
    settings: HashMap<InputDeviceId, TouchpadSettings>,
}

impl TouchpadManager {
    /// Returns the active device profile or the AureaOS default.
    pub fn settings(&self, device: InputDeviceId) -> TouchpadSettings {
        self.settings.get(&device).copied().unwrap_or_default()
    }

    /// Sets a profile only for a currently registered touchpad.
    pub fn set_settings(
        &mut self,
        provider: &impl InputDeviceProvider,
        device: InputDeviceId,
        settings: TouchpadSettings,
    ) -> bool {
        if !provider
            .device(device)
            .is_some_and(|descriptor| descriptor.kind == InputDeviceKind::Touchpad)
        {
            return false;
        }
        self.settings.insert(device, settings);
        true
    }

    /// Removes preferences when a device is reclassified.
    pub fn reconcile_kind(&mut self, device: InputDeviceId, kind: InputDeviceKind) {
        if kind != InputDeviceKind::Touchpad {
            self.settings.remove(&device);
        }
    }

    /// Removes all runtime preferences for a disconnected or replaced device.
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
mod tests {
    use super::*;
    use aurea_desktop_api::input::{
        InputDeviceCapabilities, InputDeviceDescriptor, InputDeviceEvent,
    };
    use std::sync::mpsc::Receiver;

    struct Devices(Vec<InputDeviceDescriptor>);

    impl InputDeviceProvider for Devices {
        fn devices(&self) -> Vec<InputDeviceDescriptor> {
            self.0.clone()
        }
        fn device(&self, id: InputDeviceId) -> Option<InputDeviceDescriptor> {
            self.0.iter().find(|entry| entry.id == id).cloned()
        }
        fn subscribe(&self) -> Receiver<InputDeviceEvent> {
            let (_sender, receiver) = std::sync::mpsc::channel();
            receiver
        }
        fn snapshot_and_subscribe(
            &self,
        ) -> (Vec<InputDeviceDescriptor>, Receiver<InputDeviceEvent>) {
            let (sender, receiver) = std::sync::mpsc::channel();
            drop(sender);
            (self.devices(), receiver)
        }
    }

    fn descriptor(id: u64, kind: InputDeviceKind) -> InputDeviceDescriptor {
        InputDeviceDescriptor {
            id: InputDeviceId(id),
            kind,
            name: format!("Touchpad test {id}"),
            vendor_id: None,
            product_id: None,
            persistent_id: None,
            tablet_model: None,
            capabilities: InputDeviceCapabilities::default(),
        }
    }

    #[test]
    fn profiles_are_isolated_and_default_is_used_when_absent() {
        let devices = Devices(vec![
            descriptor(1, InputDeviceKind::Touchpad),
            descriptor(2, InputDeviceKind::Touchpad),
        ]);
        let mut manager = TouchpadManager::default();
        let first = TouchpadSettings::default().with_tap_to_click(false);
        let second = TouchpadSettings::default().with_natural_scrolling(true);
        assert!(manager.set_settings(&devices, InputDeviceId(1), first));
        assert!(manager.set_settings(&devices, InputDeviceId(2), second));
        assert_eq!(manager.settings(InputDeviceId(1)), first);
        assert_eq!(manager.settings(InputDeviceId(2)), second);
        assert_eq!(
            manager.settings(InputDeviceId(3)),
            TouchpadSettings::default()
        );
    }

    #[test]
    fn profiles_reject_non_touchpad_and_unknown_devices() {
        let devices = Devices(vec![
            descriptor(1, InputDeviceKind::Mouse),
            descriptor(2, InputDeviceKind::Tablet),
        ]);
        let mut manager = TouchpadManager::default();
        let profile = TouchpadSettings::default();
        assert!(!manager.set_settings(&devices, InputDeviceId(1), profile));
        assert!(!manager.set_settings(&devices, InputDeviceId(2), profile));
        assert!(!manager.set_settings(&devices, InputDeviceId(3), profile));
        assert!(manager.is_empty());
    }

    #[test]
    fn reclassification_and_disconnect_clear_only_the_target_device() {
        let devices = Devices(vec![
            descriptor(1, InputDeviceKind::Touchpad),
            descriptor(2, InputDeviceKind::Touchpad),
        ]);
        let mut manager = TouchpadManager::default();
        let profile = TouchpadSettings::default().with_tap_to_click(false);
        assert!(manager.set_settings(&devices, InputDeviceId(1), profile));
        assert!(manager.set_settings(&devices, InputDeviceId(2), profile));
        manager.reconcile_kind(InputDeviceId(1), InputDeviceKind::Mouse);
        assert_eq!(
            manager.settings(InputDeviceId(1)),
            TouchpadSettings::default()
        );
        assert_eq!(manager.settings(InputDeviceId(2)), profile);
        assert!(manager.remove_device(InputDeviceId(2)));
        assert!(!manager.remove_device(InputDeviceId(2)));
        assert!(manager.is_empty());
    }
}
