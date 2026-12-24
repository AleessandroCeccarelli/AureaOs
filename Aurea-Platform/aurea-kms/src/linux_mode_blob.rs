// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native DRM mode-blob ownership for atomic KMS modesets.

use drm::control::{property::Value, Device as ControlDevice, Mode};

/// Owns one kernel property blob containing a DRM mode description.
///
/// Keep this value alive while any active CRTC MODE_ID property references
/// the blob. Destroy it only after a later atomic commit has detached or
/// replaced that mode. The borrow prevents the descriptor owner from being
/// dropped before the blob guard.
pub struct KmsModeBlob<'device, D: ControlDevice> {
    device: &'device D,
    id: u64,
}

impl<'device, D: ControlDevice> KmsModeBlob<'device, D> {
    /// Creates a kernel property blob from the exact DRM mode structure.
    pub fn create(device: &'device D, mode: &Mode) -> Result<Self, String> {
        let value = device.create_property_blob(mode)
            .map_err(|error| error.to_string())?;
        match value {
            Value::Blob(id) if id != 0 => Ok(Self { device, id }),
            Value::Blob(_) => Err("kernel returned a zero DRM mode-blob ID".into()),
            _ => Err("kernel returned a non-blob value for a DRM mode blob".into()),
        }
    }

    /// Returns the kernel blob identifier for the atomic MODE_ID property.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Returns the raw value expected by an atomic blob property.
    pub const fn raw_value(&self) -> u64 {
        self.id
    }
}

impl<D: ControlDevice> Drop for KmsModeBlob<'_, D> {
    fn drop(&mut self) {
        // Drop cannot report ioctl errors. Explicitly destroy through
        // destroy(self) when the caller needs to observe failure.
        let _ = self.device.destroy_property_blob(self.id);
    }
}

impl<'device, D: ControlDevice> KmsModeBlob<'device, D> {
    /// Destroys the blob and returns any kernel error to the caller.
    ///
    /// The caller must first ensure no active CRTC still references this ID.
    pub fn destroy(self) -> Result<(), String> {
        let result = self.device.destroy_property_blob(self.id)
            .map_err(|error| error.to_string());
        std::mem::forget(self);
        result
    }
}
