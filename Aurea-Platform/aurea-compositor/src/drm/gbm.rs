// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! GBM device ownership and lifecycle management.

use std::{collections::HashMap, error::Error, fmt, os::fd::{AsFd, OwnedFd}};

use aurea_drm::DrmDeviceIdentity;
use gbm::Device as GbmDevice;

/// Errors returned by the GBM device manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GbmDeviceManagerError {
    /// A GBM device is already registered for this AureaOS DRM identity.
    DeviceAlreadyRegistered(DrmDeviceIdentity),

    /// GBM initialization failed for the requested DRM node.
    InitializationFailed { node: DrmDeviceIdentity, message: String },
}

impl fmt::Display for GbmDeviceManagerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceAlreadyRegistered(node) => {
                write!(formatter, "GBM device is already registered: {node}")
            }
            Self::InitializationFailed { node, message } => {
                write!(
                    formatter,
                    "Failed to initialize GBM device {node}: {message}"
                )
            }
        }
    }
}

impl Error for GbmDeviceManagerError {}

/// Owns one GBM device for each initialized DRM device.
///
/// GBM devices share the reference-counted DRM file descriptor.
/// They do not independently open or acquire the DRM device.
pub struct GbmDeviceManager {
    devices: HashMap<DrmDeviceIdentity, GbmDevice<OwnedFd>>,
}

impl Default for GbmDeviceManager {
    fn default() -> Self {
        Self::new()
    }
}

impl GbmDeviceManager {
    /// Creates an empty GBM device manager.
    pub fn new() -> Self {
        Self {
            devices: HashMap::new(),
        }
    }

    /// Initializes and registers a GBM device for an opened DRM device.
    ///
    /// The descriptor is duplicated from the Aurea Session registration. GBM owns
    /// the duplicate while Aurea Session retains authority over the registration.
    pub fn register(
        &mut self,
        node: DrmDeviceIdentity,
        drm_fd: &OwnedFd,
    ) -> Result<(), GbmDeviceManagerError> {
        if self.devices.contains_key(&node) {
            return Err(GbmDeviceManagerError::DeviceAlreadyRegistered(node));
        }

        let device = GbmDevice::new(drm_fd.as_fd().try_clone_to_owned().map_err(|error| {
            GbmDeviceManagerError::InitializationFailed {
                node,
                message: error.to_string(),
            }
        })?).map_err(|error| {
            GbmDeviceManagerError::InitializationFailed {
                node,
                message: error.to_string(),
            }
        })?;

        self.devices.insert(node, device);

        Ok(())
    }

    /// Returns a GBM device for the requested DRM node.
    pub fn get(&self, node: DrmDeviceIdentity) -> Option<&GbmDevice<OwnedFd>> {
        self.devices.get(&node)
    }

    /// Removes a GBM device and releases its GBM resources.
    pub fn remove(&mut self, node: DrmDeviceIdentity) -> bool {
        self.devices.remove(&node).is_some()
    }

    /// Removes every registered GBM device.
    pub fn clear(&mut self) {
        self.devices.clear();
    }

    /// Returns whether a GBM device is registered for this DRM node.
    pub fn contains(&self, node: DrmDeviceIdentity) -> bool {
        self.devices.contains_key(&node)
    }

    /// Returns the number of registered GBM devices.
    pub fn len(&self) -> usize {
        self.devices.len()
    }

    /// Returns whether no GBM devices are registered.
    pub fn is_empty(&self) -> bool {
        self.devices.is_empty()
    }

    /// Returns an iterator over registered GBM devices.
    pub fn iter(&self) -> impl Iterator<Item = (&DrmDeviceIdentity, &GbmDevice<OwnedFd>)> {
        self.devices.iter()
    }
}
