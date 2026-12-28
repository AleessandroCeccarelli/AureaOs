// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input
// Copyright (C) 2026 Alessandro Ceccarelli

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
