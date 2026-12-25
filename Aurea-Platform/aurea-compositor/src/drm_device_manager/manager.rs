// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates DRM inventory with session-owned descriptor acquisition.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use aurea_drm::{DrmDeviceIdentity, DrmDeviceRegistry};
use aurea_kms::{DrmDeviceLifecycle, DrmDeviceResource};
use aurea_session::SessionEvent;

use crate::session_manager::SessionManager;

use super::{
    DrmDeviceManagerError,
    managed_device::ManagedDrmDevice,
};

/// Owns discovered DRM metadata and coordinates descriptor lifetime.
///
/// Discovery metadata remains in aurea-drm. Session access remains in
/// SessionManager. This manager coordinates the two and tracks KMS-dependent
/// resource leases before a device registration can be closed.
pub struct DrmDeviceManager {
    // Open descriptor owners are dropped before the session owner.
    open_devices: HashMap<DrmDeviceIdentity, ManagedDrmDevice>,
    registry: DrmDeviceRegistry,
    session: SessionManager,
}

impl DrmDeviceManager {
    /// Creates a DRM manager around an already-open session manager.
    pub fn new(session: SessionManager) -> Self {
        Self {
            open_devices: HashMap::new(),
            registry: DrmDeviceRegistry::new(),
            session,
        }
    }

    /// Opens the seat session and creates an empty DRM inventory.
    pub fn open() -> Result<Self, DrmDeviceManagerError> {
        Ok(Self::new(SessionManager::open()?))
    }

    /// Returns whether the underlying seat session currently permits access.
    pub fn session_is_active(&self) -> bool {
        self.session.is_active()
    }

    /// Dispatches seat events without leaking libseat event types.
    pub fn dispatch_session_events(&mut self) -> Result<Vec<SessionEvent>, DrmDeviceManagerError> {
        Ok(self.session.dispatch()?)
    }

    /// Registers a discovered DRM node using its kernel device identity.
    pub fn register_discovered_device(
        &mut self,
        path: impl Into<PathBuf>,
    ) -> Result<DrmDeviceIdentity, DrmDeviceManagerError> {
        let path = path.into();
        let identity = DrmDeviceIdentity::from_device_path(&path)?
            .ok_or_else(|| DrmDeviceManagerError::DeviceIdentityUnavailable(path.clone()))?;
        self.registry.register(identity, path)?;
        Ok(identity)
    }

    /// Selects the primary DRM device from the discovered inventory.
    pub fn set_primary_device(
        &mut self,
        identity: DrmDeviceIdentity,
    ) -> Result<(), DrmDeviceManagerError> {
        self.registry.set_primary(identity)?;
        Ok(())
    }

    /// Returns the selected primary DRM device identity.
    pub fn primary_device(&self) -> Option<DrmDeviceIdentity> {
        self.registry.primary_identity()
    }

    /// Returns the number of discovered DRM devices.
    pub fn discovered_device_count(&self) -> usize {
        self.registry.len()
    }

    /// Opens a discovered DRM node through the active AureaOS session.
    ///
    /// Identity is checked again on the opened descriptor to avoid trusting a
    /// path that changed between discovery and session acquisition.
    pub fn open_device(
        &mut self,
        identity: DrmDeviceIdentity,
    ) -> Result<(), DrmDeviceManagerError> {
        if self.open_devices.contains_key(&identity) {
            return Err(DrmDeviceManagerError::DeviceAlreadyOpen(identity));
        }
        if !self.session.is_active() {
            return Err(DrmDeviceManagerError::SessionInactive);
        }

        let path = self.registry.get(identity)
            .ok_or(DrmDeviceManagerError::UnknownDevice(identity))?
            .path()
            .to_path_buf();

        let session_device = self.session.open_device(&path)?;
        let actual = match DrmDeviceIdentity::from_device_fd(session_device.as_fd()) {
            Ok(Some(actual)) => actual,
            Ok(None) => {
                self.session.close_device(session_device)?;
                return Err(DrmDeviceManagerError::DeviceIdentityUnavailable(path));
            }
            Err(error) => {
                self.session.close_device(session_device)?;
                return Err(DrmDeviceManagerError::Io(error));
            }
        };

        if actual != identity {
            self.session.close_device(session_device)?;
            return Err(DrmDeviceManagerError::DeviceIdentityMismatch {
                expected: identity,
                actual,
            });
        }

        let mut lifecycle = DrmDeviceLifecycle::new();
        if let Err(error) = lifecycle.open() {
            self.session.close_device(session_device)?;
            return Err(error.into());
        }
        let managed = ManagedDrmDevice::new(session_device, identity, lifecycle);
        self.open_devices.insert(identity, managed);
        Ok(())
    }

    /// Acquires a dependent resource lease before a KMS consumer uses the device.
    pub fn acquire_resource(
        &mut self,
        identity: DrmDeviceIdentity,
        resource: DrmDeviceResource,
    ) -> Result<(), DrmDeviceManagerError> {
        let device = self.open_devices.get_mut(&identity)
            .ok_or(DrmDeviceManagerError::UnknownDevice(identity))?;
        device.acquire(resource)?;
        Ok(())
    }

    /// Releases a dependent resource lease after the consumer has destroyed it.
    pub fn release_resource(
        &mut self,
        identity: DrmDeviceIdentity,
        resource: DrmDeviceResource,
    ) -> Result<(), DrmDeviceManagerError> {
        let device = self.open_devices.get_mut(&identity)
            .ok_or(DrmDeviceManagerError::UnknownDevice(identity))?;
        device.release(resource)?;
        Ok(())
    }

    /// Closes a DRM device only after all KMS-dependent resource leases drain.
    pub fn close_device(
        &mut self,
        identity: DrmDeviceIdentity,
    ) -> Result<(), DrmDeviceManagerError> {
        let device = self.open_devices.get_mut(&identity)
            .ok_or(DrmDeviceManagerError::UnknownDevice(identity))?;
        device.begin_close()?;

        let device = self.open_devices.remove(&identity)
            .expect("device was checked before removal");
        let (session_device, mut lifecycle) = device.into_parts();
        self.session.close_device(session_device)?;
        lifecycle.closed()?;
        Ok(())
    }

    /// Returns the number of currently open DRM devices.
    pub fn open_device_count(&self) -> usize {
        self.open_devices.len()
    }

    /// Returns the registered path for a discovered device.
    pub fn device_path(&self, identity: DrmDeviceIdentity) -> Option<&Path> {
        self.registry.get(identity).map(|device| device.path())
    }
}
