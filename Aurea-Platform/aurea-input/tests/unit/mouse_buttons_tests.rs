// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use aurea_desktop_api::input::{
    InputDeviceCapabilities, InputDeviceDescriptor, InputDeviceEvent,
};
use std::sync::mpsc::{self, Receiver};

struct Provider(InputDeviceDescriptor);
impl InputDeviceProvider for Provider {
    fn devices(&self) -> Vec<InputDeviceDescriptor> {
        vec![self.0.clone()]
    }
    fn device(&self, id: InputDeviceId) -> Option<InputDeviceDescriptor> {
        (self.0.id == id).then(|| self.0.clone())
    }
    fn subscribe(&self) -> Receiver<InputDeviceEvent> {
        mpsc::channel().1
    }
    fn snapshot_and_subscribe(
        &self,
    ) -> (Vec<InputDeviceDescriptor>, Receiver<InputDeviceEvent>) {
        (self.devices(), self.subscribe())
    }
}
fn provider() -> Provider {
    Provider(InputDeviceDescriptor {
        id: InputDeviceId(4),
        kind: InputDeviceKind::Mouse,
        name: "test".into(),
        vendor_id: None,
        product_id: None,
        persistent_id: None,
        tablet_model: None,
        capabilities: InputDeviceCapabilities::default(),
    })
}

#[test]
fn only_observed_auxiliary_buttons_can_be_mapped() {
    let p = provider();
    let mut m = MouseButtonManager::new();
    assert!(!m.observe(&p, InputDeviceId(4), 0x112));
    assert!(m.observe(&p, InputDeviceId(4), 0x113));
    assert!(m.can_map(InputDeviceId(4), 0x113));
    assert!(!m.can_map(InputDeviceId(4), 0x118));
    assert!(!m.observe(&p, InputDeviceId(4), 0x118));
}

#[test]
fn mapping_is_latched_until_physical_release() {
    let p = provider();
    let mut m = MouseButtonManager::new();
    assert!(!m.set_mapping(InputDeviceId(4), 0x113, PointerButtonAction::Primary));
    assert!(m.observe(&p, InputDeviceId(4), 0x113));
    assert!(!m.set_mapping(InputDeviceId(4), 0x118, PointerButtonAction::Primary));
    assert!(m.set_mapping(InputDeviceId(4), 0x113, PointerButtonAction::Primary));
    assert_eq!(m.resolve(InputDeviceId(4), 0x113, true), Some(0x110));
    m.set_mapping(InputDeviceId(4), 0x113, PointerButtonAction::Secondary);
    assert_eq!(m.resolve(InputDeviceId(4), 0x113, true), Some(0x110));
    assert_eq!(m.resolve(InputDeviceId(4), 0x113, false), Some(0x110));
}

#[test]
fn shared_seat_button_releases_only_after_last_device() {
    let mut m = MouseButtonManager::new();
    assert!(m.update_physical(InputDeviceId(1), 0x113, 0x110, true));
    assert!(!m.update_physical(InputDeviceId(2), 0x113, 0x110, true));
    assert!(!m.update_physical(InputDeviceId(1), 0x113, 0x110, false));
    assert!(m.update_physical(InputDeviceId(2), 0x113, 0x110, false));
}

#[test]
fn duplicate_physical_transitions_do_not_duplicate_seat_buttons() {
    let mut m = MouseButtonManager::new();
    let device = InputDeviceId(8);

    assert!(m.update_physical(device, 0x110, 0x110, true));
    assert!(!m.update_physical(device, 0x110, 0x110, true));
    assert!(m.update_physical(device, 0x110, 0x110, false));
    assert!(!m.update_physical(device, 0x110, 0x110, false));
}

#[test]
fn disconnect_releases_shared_button_only_after_last_device() {
    let mut m = MouseButtonManager::new();
    let first = InputDeviceId(31);
    let second = InputDeviceId(32);

    assert!(m.update_physical(first, 0x110, 0x110, true));
    assert!(!m.update_physical(second, 0x110, 0x110, true));
    assert!(m.take_released_by_device(first).is_empty());
    assert_eq!(m.take_released_by_device(second), vec![0x110]);
}

#[test]
fn disabled_button_mapping_stays_latched_until_release() {
    let p = provider();
    let mut m = MouseButtonManager::new();
    let device = InputDeviceId(4);
    assert!(m.observe(&p, device, 0x113));
    assert!(m.set_mapping(device, 0x113, PointerButtonAction::Disabled));

    assert_eq!(m.resolve(device, 0x113, true), None);
    assert!(m.set_mapping(device, 0x113, PointerButtonAction::PassThrough));
    assert_eq!(m.resolve(device, 0x113, true), None);
    assert_eq!(m.resolve(device, 0x113, false), None);
    assert_eq!(m.resolve(device, 0x113, true), Some(0x113));
}

#[test]
fn removing_device_discards_button_latches_and_device_scoped_state() {
    let p = provider();
    let mut m = MouseButtonManager::new();
    let device = InputDeviceId(4);
    assert!(m.observe(&p, device, 0x113));
    assert!(m.set_mapping(device, 0x113, PointerButtonAction::Primary));
    assert_eq!(m.resolve(device, 0x113, true), Some(0x110));
    assert!(m.update_physical(device, 0x113, 0x110, true));

    m.remove_device(device);

    assert!(m.observed(device).is_empty());
    assert_eq!(m.resolve(device, 0x113, true), Some(0x113));
    assert!(m.take_released_by_device(device).is_empty());
}
