// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Aurea KMS access over descriptors owned by Aurea Session.

use std::os::fd::OwnedFd;
use aurea_kms::{DrmDeviceResource, LinuxDrmDevice};
use super::{DrmDevice, DrmDeviceError};

impl DrmDevice {
    pub fn try_clone_session_fd(&self) -> Result<OwnedFd, DrmDeviceError> {
        self.session_device.as_ref()
            .ok_or_else(|| DrmDeviceError::CloseFailed("AureaOS session registration is missing".into()))?
            .try_clone_fd()
            .map_err(|e| DrmDeviceError::OpenFailed(e.to_string()))
    }

    pub fn native_kms_device(&self) -> Result<LinuxDrmDevice<OwnedFd>, DrmDeviceError> {
        let descriptor = self.try_clone_session_fd()?;
        Ok(LinuxDrmDevice::from_session_descriptor(descriptor, self.identity))
    }

    pub(crate) fn acquire_resource(&mut self, resource: DrmDeviceResource) -> Result<(), DrmDeviceError> {
        self.lifecycle.acquire(resource).map_err(|e| DrmDeviceError::OpenFailed(format!("DRM resource acquisition rejected: {e}")))
    }

    pub(crate) fn release_resource(&mut self, resource: DrmDeviceResource) -> Result<(), DrmDeviceError> {
        self.lifecycle.release(resource).map_err(|e| DrmDeviceError::CloseFailed(format!("DRM resource release rejected: {e}")))
    }
}
