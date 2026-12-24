// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/device_settings.rs.

use super::*;
use aurea_desktop_api::input::{
    InputDeviceCapabilities, InputDeviceDescriptor, InputDeviceEvent, InputDeviceProvider,
};
use std::sync::mpsc::Receiver;

struct Devices(Vec<InputDeviceDescriptor>);

impl InputDeviceProvider for Devices {
    fn devices(&self) -> Vec<InputDeviceDescriptor> {
        self.0.clone()
    }
    fn device(&self, id: InputDeviceId) -> Option<InputDeviceDescriptor> {
        self.0.iter().find(|device| device.id == id).cloned()
    }
    fn subscribe(&self) -> Receiver<InputDeviceEvent> {
        let (_tx, rx) = std::sync::mpsc::channel();
        rx
    }
    fn snapshot_and_subscribe(&self) -> (Vec<InputDeviceDescriptor>, Receiver<InputDeviceEvent>) {
        let (tx, rx) = std::sync::mpsc::channel();
        drop(tx);
        (self.devices(), rx)
    }
}

fn descriptor(id: u64, kind: InputDeviceKind) -> InputDeviceDescriptor {
    InputDeviceDescriptor {
        id: InputDeviceId(id),
        kind,
        name: format!("Device {id}"),
        vendor_id: None,
        product_id: None,
        persistent_id: None,
        tablet_model: None,
        capabilities: InputDeviceCapabilities::default(),
    }
}

#[test]
fn touchpad_profile_rejects_non_touchpad_devices() {
    let devices = Devices(vec![descriptor(3, InputDeviceKind::Mouse)]);
    let mut settings = PointingDeviceSettings::default();
    assert!(!settings.set_touchpad(&devices, InputDeviceId(3), TouchpadSettings::default()));
}

#[test]
fn touchpad_profiles_are_independent_and_fall_back_to_defaults() {
    let devices = Devices(vec![
        descriptor(1, InputDeviceKind::Touchpad),
        descriptor(2, InputDeviceKind::Touchpad),
    ]);
    let mut settings = PointingDeviceSettings::default();
    let first = TouchpadSettings::new(false, true, false, true, false);
    let second = TouchpadSettings::new(true, false, true, false, true);
    assert!(settings.set_touchpad(&devices, InputDeviceId(1), first));
    assert!(settings.set_touchpad(&devices, InputDeviceId(2), second));
    assert_eq!(settings.touchpad(InputDeviceId(1)), first);
    assert_eq!(settings.touchpad(InputDeviceId(2)), second);
    assert_eq!(
        settings.touchpad(InputDeviceId(3)),
        TouchpadSettings::default()
    );
}

#[test]
fn reclassification_and_removal_clear_touchpad_overrides() {
    let devices = Devices(vec![descriptor(5, InputDeviceKind::Touchpad)]);
    let mut settings = PointingDeviceSettings::default();
    let profile = TouchpadSettings::new(false, true, false, true, false);
    assert!(settings.set_touchpad(&devices, InputDeviceId(5), profile));

    settings.reconcile_kind(InputDeviceId(5), InputDeviceKind::Mouse);
    assert_eq!(
        settings.touchpad(InputDeviceId(5)),
        TouchpadSettings::default()
    );

    assert!(settings.set_touchpad(&devices, InputDeviceId(5), profile));
    settings.remove(InputDeviceId(5));
    assert_eq!(
        settings.touchpad(InputDeviceId(5)),
        TouchpadSettings::default()
    );
}
