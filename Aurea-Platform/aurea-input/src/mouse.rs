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
            name: format!("Mouse test {id}"),
            vendor_id: None,
            product_id: None,
            persistent_id: None,
            tablet_model: None,
            capabilities: InputDeviceCapabilities::default(),
        }
    }

    fn profile(speed: f64) -> PointerSettings {
        PointerSettings::new(
            aurea_desktop_api::input::PointerAccelerationProfile::Flat,
            speed,
            false,
        )
        .unwrap()
    }

    #[test]
    fn profiles_are_isolated_per_mouse_and_use_the_desktop_fallback() {
        let devices = Devices(vec![
            descriptor(1, InputDeviceKind::Mouse),
            descriptor(2, InputDeviceKind::Mouse),
        ]);
        let mut manager = MouseManager::default();
        let first = profile(0.4);
        let second = profile(0.8);
        assert!(manager.set_settings(&devices, InputDeviceId(1), first));
        assert!(manager.set_settings(&devices, InputDeviceId(2), second));
        assert_eq!(manager.settings(InputDeviceId(1), profile(0.6)), first);
        assert_eq!(manager.settings(InputDeviceId(2), profile(0.6)), second);
        assert_eq!(
            manager.settings(InputDeviceId(3), profile(0.6)),
            profile(0.6)
        );
    }

    #[test]
    fn profiles_reject_non_mouse_and_unknown_devices() {
        let devices = Devices(vec![
            descriptor(1, InputDeviceKind::Touchpad),
            descriptor(2, InputDeviceKind::Tablet),
        ]);
        let mut manager = MouseManager::default();
        assert!(!manager.set_settings(&devices, InputDeviceId(1), profile(0.5)));
        assert!(!manager.set_settings(&devices, InputDeviceId(2), profile(0.5)));
        assert!(!manager.set_settings(&devices, InputDeviceId(3), profile(0.5)));
        assert!(manager.is_empty());
    }

    #[test]
    fn reclassification_and_disconnect_clear_only_the_target_mouse() {
        let devices = Devices(vec![
            descriptor(1, InputDeviceKind::Mouse),
            descriptor(2, InputDeviceKind::Mouse),
        ]);
        let mut manager = MouseManager::default();
        assert!(manager.set_settings(&devices, InputDeviceId(1), profile(0.4)));
        assert!(manager.set_settings(&devices, InputDeviceId(2), profile(0.8)));
        manager.reconcile_kind(InputDeviceId(1), InputDeviceKind::Touchpad);
        assert_eq!(
            manager.settings(InputDeviceId(1), profile(0.6)),
            profile(0.6)
        );
        assert_eq!(
            manager.settings(InputDeviceId(2), profile(0.6)),
            profile(0.8)
        );
        assert!(manager.remove_device(InputDeviceId(2)));
        assert!(!manager.remove_device(InputDeviceId(2)));
        assert!(manager.is_empty());
    }
}
