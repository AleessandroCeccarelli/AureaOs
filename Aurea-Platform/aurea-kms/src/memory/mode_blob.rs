// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native DRM mode-blob ownership for atomic KMS modesets.

use std::{error::Error, fmt, os::fd::OwnedFd};

use aurea_drm::{DrmDeviceIdentity, DrmNativeModeSelection};
use drm::control::{Device as ControlDevice, property::Value, Mode};

use crate::LinuxDrmDevice;

/// Failed explicit mode-blob destruction retaining the live owner.
pub struct KmsModeBlobDestroyError {
    guard: KmsModeBlob,
    message: String,
}

impl KmsModeBlobDestroyError {
    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn into_guard(self) -> KmsModeBlob {
        self.guard
    }
}

impl fmt::Debug for KmsModeBlobDestroyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("KmsModeBlobDestroyError")
            .field("message", &self.message)
            .finish_non_exhaustive()
    }
}

impl fmt::Display for KmsModeBlobDestroyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for KmsModeBlobDestroyError {}

/// Owns one kernel property blob and a duplicate of its Session-admitted DRM
/// descriptor. The descriptor clone lets the guard move into Display's
/// transition/active-resource owners without borrowing their external device.
///
/// Keep this value alive while any active CRTC MODE_ID property references
/// the blob. Destroy it only after a later atomic commit has detached or
/// replaced that mode. The duplicate descriptor does not replace Aurea
/// Session's authoritative device registration or its lifecycle.
pub struct KmsModeBlob {
    device: LinuxDrmDevice<OwnedFd>,
    device_identity: DrmDeviceIdentity,
    device_generation: u64,
    id: Option<u64>,
    native_selection: Option<DrmNativeModeSelection>,
}

impl fmt::Debug for KmsModeBlob {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("KmsModeBlob")
            .field("device_identity", &self.device_identity)
            .field("device_generation", &self.device_generation)
            .field("id", &self.id)
            .finish()
    }
}

impl KmsModeBlob {
    /// Creates a blob using an owned duplicate of the exact admitted descriptor.
    pub fn create<D: std::os::fd::AsFd>(
        device: &LinuxDrmDevice<D>,
        device_generation: u64,
        mode: &Mode,
    ) -> Result<Self, String> {
        if device_generation == 0 {
            return Err("DRM mode blob requires a non-zero active device generation".into());
        }

        let device = device
            .try_clone_owned()
            .map_err(|error| error.to_string())?;
        let device_identity = device.identity();
        let value = device
            .create_property_blob(mode)
            .map_err(|error| error.to_string())?;

        match value {
            Value::Blob(id) if id != 0 => Ok(Self {
                device,
                device_identity,
                device_generation,
                id: Some(id),
                native_selection: None,
            }),
            Value::Blob(_) => Err("kernel returned a zero DRM mode-blob ID".into()),
            _ => Err("kernel returned a non-blob value for a DRM mode blob".into()),
        }
    }

    /// Creates a blob and retains the exact validated native selection that
    /// produced it. Display can later bind this evidence to one route.
    pub(crate) fn create_for_native_selection<D: std::os::fd::AsFd>(
        device: &LinuxDrmDevice<D>,
        selection: DrmNativeModeSelection,
        mode: &Mode,
    ) -> Result<Self, String> {
        let mut blob = Self::create(
            device,
            selection.catalog().device_generation(),
            mode,
        )?;
        blob.native_selection = Some(selection);
        Ok(blob)
    }

    /// Returns the native selection provenance, when this blob was created
    /// through the validated native-mode path.
    pub const fn native_selection(&self) -> Option<DrmNativeModeSelection> {
        self.native_selection
    }

    pub const fn device_identity(&self) -> DrmDeviceIdentity {
        self.device_identity
    }

    pub const fn device_generation(&self) -> u64 {
        self.device_generation
    }

    /// Returns the kernel blob identifier for the atomic MODE_ID property.
    pub fn id(&self) -> u64 {
        self.id
            .expect("live KMS mode blob must own its kernel identifier")
    }

    pub fn raw_value(&self) -> u64 {
        self.id()
    }

    /// Attempts explicit destruction while retaining ownership on failure.
    ///
    /// Callers must establish that no active CRTC references this blob before
    /// invoking this method. A failed ioctl returns the intact guard so the
    /// owner can retry or keep the device in a fail-closed teardown state.
    pub fn try_destroy(mut self) -> Result<(), KmsModeBlobDestroyError> {
        let id = self.id.take().expect("live KMS mode blob must own its kernel identifier");
        match self.device.destroy_property_blob(id) {
            Ok(()) => Ok(()),
            Err(error) => {
                self.id = Some(id);
                Err(KmsModeBlobDestroyError {
                    guard: self,
                    message: error.to_string(),
                })
            }
        }
    }
}

impl Drop for KmsModeBlob {
    fn drop(&mut self) {
        if let Some(id) = self.id.take() {
            // Drop cannot report ioctl errors. Owners requiring observable
            // failure must use try_destroy() and retain its returned guard.
            let _ = self.device.destroy_property_blob(id);
        }
    }
}
