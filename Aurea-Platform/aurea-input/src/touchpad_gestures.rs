// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral ownership of per-device touchpad gesture profiles.

use std::collections::HashMap;

use aurea_desktop_api::input::{
    GestureProfile, GestureProfileError, InputDeviceId, InputDeviceKind, InputDeviceProvider,
};

/// Why a touchpad gesture profile update was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchpadGestureManagerError {
    InvalidProfile(GestureProfileError),
    DeviceUnavailable,
}

/// Owns validated gesture policy independently from gesture event decoding and
/// desktop action dispatch. Persistent storage remains an external adapter.
#[derive(Debug, Clone, Default)]
pub struct TouchpadGestureManager {
    default_profile: GestureProfile,
    device_profiles: HashMap<InputDeviceId, GestureProfile>,
}

impl TouchpadGestureManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the shared fallback profile after validation.
    pub fn set_default_profile(
        &mut self,
        profile: GestureProfile,
    ) -> Result<(), GestureProfileError> {
        profile.validate()?;
        self.default_profile = profile;
        Ok(())
    }

    pub fn default_profile(&self) -> &GestureProfile {
        &self.default_profile
    }

    /// Assigns a validated profile only to a currently registered touchpad.
    pub fn set_device_profile(
        &mut self,
        provider: &impl InputDeviceProvider,
        device: InputDeviceId,
        profile: GestureProfile,
    ) -> Result<(), TouchpadGestureManagerError> {
        profile
            .validate()
            .map_err(TouchpadGestureManagerError::InvalidProfile)?;
        if !provider
            .device(device)
            .is_some_and(|descriptor| descriptor.kind == InputDeviceKind::Touchpad)
        {
            return Err(TouchpadGestureManagerError::DeviceUnavailable);
        }
        self.device_profiles.insert(device, profile);
        Ok(())
    }

    /// Returns the effective profile, using the shared default when absent.
    pub fn device_profile(&self, device: InputDeviceId) -> &GestureProfile {
        self.device_profiles
            .get(&device)
            .unwrap_or(&self.default_profile)
    }

    pub fn remove_device(&mut self, device: InputDeviceId) -> bool {
        self.device_profiles.remove(&device).is_some()
    }

    pub fn reconcile_kind(&mut self, device: InputDeviceId, kind: InputDeviceKind) {
        if kind != InputDeviceKind::Touchpad {
            self.device_profiles.remove(&device);
        }
    }

    pub fn len(&self) -> usize {
        self.device_profiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.device_profiles.is_empty()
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
            name: format!("Gesture device {id}"),
            vendor_id: None,
            product_id: None,
            persistent_id: None,
            tablet_model: None,
            capabilities: InputDeviceCapabilities::default(),
        }
    }

    fn profile(fingers: u32) -> GestureProfile {
        GestureProfile {
            workspace_swipe_fingers: fingers,
            ..GestureProfile::default()
        }
    }

    #[test]
    fn device_profiles_are_isolated_and_fall_back_to_default() {
        let devices = Devices(vec![
            descriptor(1, InputDeviceKind::Touchpad),
            descriptor(2, InputDeviceKind::Touchpad),
        ]);
        let mut manager = TouchpadGestureManager::new();
        let first = profile(4);
        let second = profile(5);
        assert!(
            manager
                .set_device_profile(&devices, InputDeviceId(1), first.clone())
                .is_ok()
        );
        assert!(
            manager
                .set_device_profile(&devices, InputDeviceId(2), second.clone())
                .is_ok()
        );
        assert_eq!(manager.device_profile(InputDeviceId(1)), &first);
        assert_eq!(manager.device_profile(InputDeviceId(2)), &second);
        assert_eq!(
            manager.device_profile(InputDeviceId(3)),
            manager.default_profile()
        );
    }

    #[test]
    fn invalid_or_non_touchpad_profiles_are_rejected_without_mutation() {
        let devices = Devices(vec![
            descriptor(1, InputDeviceKind::Mouse),
            descriptor(2, InputDeviceKind::Touchpad),
        ]);
        let mut manager = TouchpadGestureManager::new();
        assert_eq!(
            manager.set_device_profile(&devices, InputDeviceId(1), profile(4)),
            Err(TouchpadGestureManagerError::DeviceUnavailable)
        );
        assert_eq!(
            manager.set_device_profile(&devices, InputDeviceId(2), profile(0)),
            Err(TouchpadGestureManagerError::InvalidProfile(
                GestureProfileError::InvalidFingerCount
            ))
        );
        assert!(manager.is_empty());
    }

    #[test]
    fn device_removal_and_reclassification_clear_only_target_profile() {
        let devices = Devices(vec![
            descriptor(1, InputDeviceKind::Touchpad),
            descriptor(2, InputDeviceKind::Touchpad),
        ]);
        let mut manager = TouchpadGestureManager::new();
        manager
            .set_device_profile(&devices, InputDeviceId(1), profile(4))
            .unwrap();
        manager
            .set_device_profile(&devices, InputDeviceId(2), profile(5))
            .unwrap();
        manager.reconcile_kind(InputDeviceId(1), InputDeviceKind::Mouse);
        assert_eq!(
            manager.device_profile(InputDeviceId(1)),
            manager.default_profile()
        );
        assert_eq!(manager.device_profile(InputDeviceId(2)), &profile(5));
        assert!(manager.remove_device(InputDeviceId(2)));
        assert!(!manager.remove_device(InputDeviceId(2)));
        assert!(manager.is_empty());
    }
}
