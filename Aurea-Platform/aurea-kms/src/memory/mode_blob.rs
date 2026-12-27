// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native DRM mode-blob ownership for atomic KMS modesets.

use std::{error::Error, fmt};

use drm::control::{Device as ControlDevice, Mode, property::Value};

/// Failed explicit mode-blob destruction retaining the live owner.
pub struct KmsModeBlobDestroyError<'device, D: ControlDevice> {
    guard: KmsModeBlob<'device, D>,
    message: String,
}

impl<'device, D: ControlDevice> KmsModeBlobDestroyError<'device, D> {
    pub fn message(&self) -> &str { &self.message }
    pub fn into_guard(self) -> KmsModeBlob<'device, D> { self.guard }
}

impl<D: ControlDevice> fmt::Debug for KmsModeBlobDestroyError<'_, D> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("KmsModeBlobDestroyError")
            .field("message", &self.message).finish_non_exhaustive()
    }
}
impl<D: ControlDevice> fmt::Display for KmsModeBlobDestroyError<'_, D> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}
impl<D: ControlDevice> Error for KmsModeBlobDestroyError<'_, D> {}

/// Owns one kernel property blob containing a DRM mode description.
///
/// Keep this value alive while any active CRTC MODE_ID property references
/// the blob. Destroy it only after a later atomic commit has detached or
/// replaced that mode. The borrow prevents the descriptor owner from being
/// dropped before the blob guard.
pub struct KmsModeBlob<'device, D: ControlDevice> {
    device: &'device D,
    id: Option<u64>,
}

impl<'device, D: ControlDevice> KmsModeBlob<'device, D> {
    /// Creates a kernel property blob from the exact DRM mode structure.
    pub fn create(device: &'device D, mode: &Mode) -> Result<Self, String> {
        let value = device
            .create_property_blob(mode)
            .map_err(|error| error.to_string())?;
        match value {
            Value::Blob(id) if id != 0 => Ok(Self {
                device,
                id: Some(id),
            }),
            Value::Blob(_) => Err("kernel returned a zero DRM mode-blob ID".into()),
            _ => Err("kernel returned a non-blob value for a DRM mode blob".into()),
        }
    }

    /// Returns the kernel blob identifier for the atomic MODE_ID property.
    pub fn id(&self) -> u64 {
        self.id
            .expect("live KMS mode blob must own its kernel identifier")
    }

    /// Returns the raw value expected by an atomic blob property.
    pub fn raw_value(&self) -> u64 {
        self.id()
    }

    /// Attempts explicit destruction while retaining ownership on failure.
    ///
    /// Callers must establish that no active CRTC references this blob before
    /// invoking this method. A failed ioctl returns the intact guard so the
    /// owner can retry or keep the device in a fail-closed teardown state.
    pub fn try_destroy(mut self) -> Result<(), KmsModeBlobDestroyError<'device, D>> {
        let id = self.id.take().expect("live KMS mode blob must own its kernel identifier");
        match self.device.destroy_property_blob(id) {
            Ok(()) => Ok(()),
            Err(error) => {
                self.id = Some(id);
                Err(KmsModeBlobDestroyError { guard: self, message: error.to_string() })
            }
        }
    }

}

impl<D: ControlDevice> Drop for KmsModeBlob<'_, D> {
    fn drop(&mut self) {
        if let Some(id) = self.id.take() {
            // Drop cannot report ioctl errors. Owners requiring observable
            // failure must use try_destroy() and retain its returned guard.
            let _ = self.device.destroy_property_blob(id);
        }
    }
}
