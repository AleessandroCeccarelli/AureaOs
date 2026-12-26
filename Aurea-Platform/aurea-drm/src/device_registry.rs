// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned inventory of discovered DRM devices.
//!
//! This module contains discovery metadata and primary-device policy only.
//! Opening device descriptors, KMS access and event delivery belong to
//! separate services. The registry owns discovery metadata only.

use std::{
    collections::HashMap,
    error::Error,
    fmt,
    path::{Path, PathBuf},
};

use crate::DrmDeviceIdentity;

/// Metadata associated with a discovered DRM device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmDeviceInfo {
    identity: DrmDeviceIdentity,
    path: PathBuf,
    render_node_path: Option<PathBuf>,
}

impl DrmDeviceInfo {
    /// Returns the canonical DRM device identity.
    pub fn identity(&self) -> DrmDeviceIdentity {
        self.identity
    }

    /// Returns the primary DRM device path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns the matching render-node path, when available.
    pub fn render_node_path(&self) -> Option<&Path> {
        self.render_node_path.as_deref()
    }

    /// Returns whether this device exposes a render node.
    pub fn has_render_node(&self) -> bool {
        self.render_node_path.is_some()
    }
}

/// Errors returned by the DRM device registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrmDeviceRegistryError {
    /// The supplied DRM device path is not absolute.
    InvalidDevicePath(PathBuf),
    /// The DRM device is already registered.
    DeviceAlreadyRegistered(DrmDeviceIdentity),
    /// The requested DRM device is not registered.
    UnknownDevice(DrmDeviceIdentity),
}

impl fmt::Display for DrmDeviceRegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDevicePath(path) => {
                write!(formatter, "Invalid DRM device path: {}", path.display())
            }
            Self::DeviceAlreadyRegistered(identity) => {
                write!(formatter, "DRM device is already registered: {identity}")
            }
            Self::UnknownDevice(identity) => {
                write!(formatter, "Unknown DRM device: {identity}")
            }
        }
    }
}

impl Error for DrmDeviceRegistryError {}

/// Inventory of discovered DRM devices, keyed by AureaOS identity.
///
/// The registry owns metadata only. It never opens descriptors, creates
/// kernel objects, manages event sources, or depends on a graphics backend.
#[derive(Debug, Default)]
pub struct DrmDeviceRegistry {
    devices: HashMap<DrmDeviceIdentity, DrmDeviceInfo>,
    primary_device: Option<DrmDeviceIdentity>,
}

impl DrmDeviceRegistry {
    /// Creates an empty DRM device inventory.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a discovered DRM device.
    ///
    /// The supplied path must be absolute. Render-node discovery is kept
    /// separate until the platform discovery service supplies that metadata.
    pub fn register(
        &mut self,
        identity: DrmDeviceIdentity,
        path: impl Into<PathBuf>,
    ) -> Result<(), DrmDeviceRegistryError> {
        let path = path.into();
        if !path.is_absolute() {
            return Err(DrmDeviceRegistryError::InvalidDevicePath(path));
        }
        if self.devices.contains_key(&identity) {
            return Err(DrmDeviceRegistryError::DeviceAlreadyRegistered(identity));
        }

        self.devices.insert(
            identity,
            DrmDeviceInfo {
                identity,
                path,
                render_node_path: None,
            },
        );
        Ok(())
    }

    /// Removes a device and clears primary selection when necessary.
    pub fn remove(&mut self, identity: DrmDeviceIdentity) -> Option<DrmDeviceInfo> {
        let removed = self.devices.remove(&identity)?;
        if self.primary_device == Some(identity) {
            self.primary_device = None;
        }
        Some(removed)
    }

    /// Resolves a kernel device number to a registered AureaOS identity.
    pub fn identity_for_device_number(&self, device_number: u64) -> Option<DrmDeviceIdentity> {
        let identity = DrmDeviceIdentity::from_device_number(device_number)?;
        self.devices.contains_key(&identity).then_some(identity)
    }

    /// Returns metadata for a registered device.
    pub fn get(&self, identity: DrmDeviceIdentity) -> Option<&DrmDeviceInfo> {
        self.devices.get(&identity)
    }

    /// Resolves a registered device path to its AureaOS identity.
    pub fn identity_for_path(&self, path: &Path) -> Option<DrmDeviceIdentity> {
        self.devices
            .values()
            .find(|device| device.path() == path)
            .map(DrmDeviceInfo::identity)
    }

    /// Selects the primary device. The device must already be registered.
    pub fn set_primary(
        &mut self,
        identity: DrmDeviceIdentity,
    ) -> Result<(), DrmDeviceRegistryError> {
        if !self.devices.contains_key(&identity) {
            return Err(DrmDeviceRegistryError::UnknownDevice(identity));
        }
        self.primary_device = Some(identity);
        Ok(())
    }

    /// Returns metadata for the primary device, if configured.
    pub fn primary(&self) -> Option<&DrmDeviceInfo> {
        self.primary_device
            .and_then(|identity| self.devices.get(&identity))
    }

    /// Returns the identity of the primary device.
    pub fn primary_identity(&self) -> Option<DrmDeviceIdentity> {
        self.primary_device
    }

    /// Iterates over all discovered devices.
    pub fn devices(&self) -> impl Iterator<Item = &DrmDeviceInfo> {
        self.devices.values()
    }

    /// Returns the number of registered devices.
    pub fn len(&self) -> usize {
        self.devices.len()
    }

    /// Returns whether the inventory is empty.
    pub fn is_empty(&self) -> bool {
        self.devices.is_empty()
    }
}

#[cfg(test)]
mod tests {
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
}
