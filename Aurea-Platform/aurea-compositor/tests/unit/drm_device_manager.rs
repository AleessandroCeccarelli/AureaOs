// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tests for DRM device manager registration and lifecycle.

use aurea_drm::DrmDeviceIdentity;

use crate::drm::device_manager::{DrmDeviceManager, DrmDeviceManagerError, ManagedDrmDevice};

#[derive(Debug)]
struct FakeDevice {
    identity: DrmDeviceIdentity,
}

impl ManagedDrmDevice for FakeDevice {
    type Identity = DrmDeviceIdentity;

    fn identity(&self) -> Result<Self::Identity, DrmDeviceManagerError> {
        Ok(self.identity)
    }
}

fn identity(device_number: u64) -> DrmDeviceIdentity {
    DrmDeviceIdentity::from_device_number(device_number).unwrap()
}

fn device(minor: u32) -> FakeDevice {
    FakeDevice {
        identity: identity(u64::from(minor)),
    }
}

#[test]
fn manager_starts_empty() {
    let manager = DrmDeviceManager::<FakeDevice, DrmDeviceIdentity>::new();

    assert!(manager.is_empty());
    assert_eq!(manager.len(), 0);
    assert_eq!(manager.iter().count(), 0);
}

#[test]
fn manager_can_be_created_with_default() {
    let manager = DrmDeviceManager::<FakeDevice, DrmDeviceIdentity>::default();

    assert!(manager.is_empty());
}

#[test]
fn registers_and_looks_up_distinct_devices() {
    let mut manager = DrmDeviceManager::<FakeDevice, DrmDeviceIdentity>::new();
    assert_eq!(manager.register(device(1)).unwrap(), identity(1));
    assert_eq!(manager.register(device(2)).unwrap(), identity(2));

    assert_eq!(manager.len(), 2);
    assert!(manager.get(identity(1)).is_some());
    assert!(manager.get(identity(2)).is_some());
    assert!(manager.get(identity(3)).is_none());
}

#[test]
fn duplicate_registration_preserves_existing_device_and_manager() {
    let mut manager = DrmDeviceManager::<FakeDevice, DrmDeviceIdentity>::new();
    manager.register(device(1)).unwrap();

    assert_eq!(
        manager.register(device(1)),
        Err(DrmDeviceManagerError::DeviceAlreadyRegistered(
            "drm:1".to_string()
        ))
    );
    assert_eq!(manager.len(), 1);
}

#[test]
fn removal_only_removes_the_requested_device() {
    let mut manager = DrmDeviceManager::<FakeDevice, DrmDeviceIdentity>::new();
    manager.register(device(1)).unwrap();
    manager.register(device(2)).unwrap();

    let removed = manager.remove(identity(1));
    assert_eq!(removed.map(|device| device.identity), Some(identity(1)));
    assert!(!manager.contains(identity(1)));
    assert!(manager.contains(identity(2)));
    assert!(manager.remove(identity(3)).is_none());
    assert_eq!(manager.len(), 1);
}

#[test]
fn draining_manager_transfers_every_device_for_ordered_session_close() {
    let mut manager = DrmDeviceManager::<FakeDevice, DrmDeviceIdentity>::new();
    manager.register(device(1)).unwrap();
    manager.register(device(2)).unwrap();

    let mut drained = manager.drain();
    drained.sort_by_key(|(identity, _)| *identity);

    assert!(manager.is_empty());
    assert_eq!(
        drained.iter().map(|(identity, _)| *identity).collect::<Vec<_>>(),
        [identity(1), identity(2)]
    );
}

#[test]
fn mutable_iteration_visits_every_device() {
    let mut manager = DrmDeviceManager::<FakeDevice, DrmDeviceIdentity>::new();
    manager.register(device(1)).unwrap();
    manager.register(device(2)).unwrap();

    let visited = manager.iter_mut().map(|(identity, device)| {
        (*identity, device.identity)
    }).collect::<std::collections::HashMap<_, _>>();
    assert_eq!(visited.get(&identity(1)), Some(&identity(1)));
    assert_eq!(visited.get(&identity(2)), Some(&identity(2)));
}
