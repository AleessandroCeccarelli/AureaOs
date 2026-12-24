// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tests for DRM device manager registration and lifecycle.

use aurea_drm::DrmDeviceIdentity;

use crate::drm::{
    device::DrmDeviceError,
    device_manager::{DrmDeviceManager, DrmDeviceManagerError, ManagedDrmDevice},
};

#[derive(Debug)]
struct FakeDevice {
    identity: DrmDeviceIdentity,
    visits: usize,
}

impl ManagedDrmDevice for FakeDevice {
    type Identity = DrmDeviceIdentity;

    fn identity(&self) -> Result<Self::Identity, DrmDeviceManagerError> {
        Ok(self.identity)
    }

    fn pause(&mut self) {
        self.visits += 1;
    }

    fn activate(&mut self) -> Result<(), DrmDeviceError> {
        self.visits += 1;
        Ok(())
    }
}

fn identity(device_number: u64) -> DrmDeviceIdentity {
    DrmDeviceIdentity::from_device_number(device_number).unwrap()
}

fn device(minor: u32) -> FakeDevice {
    FakeDevice {
        identity: identity(u64::from(minor)),
        visits: 0,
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
    assert_eq!(manager.get(identity(1)).map(|device| device.visits), Some(0));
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
fn iteration_visits_and_mutates_every_device() {
    let mut manager = DrmDeviceManager::<FakeDevice, DrmDeviceIdentity>::new();
    manager.register(device(1)).unwrap();
    manager.register(device(2)).unwrap();

    let visited = manager
        .iter()
        .map(|(device_identity, _)| *device_identity)
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(visited, [identity(1), identity(2)].into_iter().collect());

    for (_, device) in manager.iter_mut() {
        device.pause();
    }
    assert!(manager.iter().all(|(_, device)| device.visits == 1));
}
