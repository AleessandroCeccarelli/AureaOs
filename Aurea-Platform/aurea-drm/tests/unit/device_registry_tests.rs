// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-drm
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn identity(value: u64) -> DrmDeviceIdentity {
    DrmDeviceIdentity::from_device_number(value).expect("nonzero device number")
}

#[test]
fn registers_and_resolves_device_by_kernel_number_and_path() {
    let mut registry = DrmDeviceRegistry::new();
    let id = identity(0x1234);
    let path = PathBuf::from("/dev/dri/card0");

    registry.register(id, path.clone()).unwrap();

    assert_eq!(registry.identity_for_device_number(0x1234), Some(id));
    assert_eq!(registry.identity_for_path(&path), Some(id));
    assert_eq!(registry.get(id).unwrap().path(), path);
    assert_eq!(registry.len(), 1);
}

#[test]
fn rejects_relative_paths_and_duplicate_identities() {
    let mut registry = DrmDeviceRegistry::new();
    let id = identity(0x1234);

    assert!(matches!(
        registry.register(id, "dev/dri/card0"),
        Err(DrmDeviceRegistryError::InvalidDevicePath(_))
    ));
    registry.register(id, "/dev/dri/card0").unwrap();
    assert_eq!(
        registry.register(id, "/dev/dri/card1"),
        Err(DrmDeviceRegistryError::DeviceAlreadyRegistered(id))
    );
    assert_eq!(registry.len(), 1);
}

#[test]
fn primary_selection_must_reference_a_registered_device() {
    let mut registry = DrmDeviceRegistry::new();
    let id = identity(0x1234);

    assert_eq!(
        registry.set_primary(id),
        Err(DrmDeviceRegistryError::UnknownDevice(id))
    );
    registry.register(id, "/dev/dri/card0").unwrap();
    registry.set_primary(id).unwrap();

    assert_eq!(registry.primary_identity(), Some(id));
    assert_eq!(registry.primary().unwrap().identity(), id);
}

#[test]
fn removing_primary_device_clears_primary_selection() {
    let mut registry = DrmDeviceRegistry::new();
    let id = identity(0x1234);
    registry.register(id, "/dev/dri/card0").unwrap();
    registry.set_primary(id).unwrap();

    assert_eq!(registry.remove(id).unwrap().identity(), id);
    assert_eq!(registry.primary_identity(), None);
    assert!(registry.is_empty());
}

#[test]
fn zero_device_number_never_resolves() {
    let registry = DrmDeviceRegistry::new();
    assert_eq!(registry.identity_for_device_number(0), None);
}
