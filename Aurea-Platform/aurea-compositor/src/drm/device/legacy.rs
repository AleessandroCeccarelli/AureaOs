// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Transitional Smithay compatibility boundary for DRM node and surface APIs.
//! No native discovery, session policy or resource lifecycle belongs here.

use drm::control::{connector, crtc, Mode};
use smithay::backend::drm::{DrmNode, DrmSurface};
use super::{DrmDevice, DrmDeviceError};

impl DrmDevice {
    /// Transitional node key for call sites not yet migrated to DrmDeviceIdentity.
    pub fn node(&self) -> Result<DrmNode, DrmDeviceError> {
        DrmNode::from_dev_id(self.identity.device_number())
            .map_err(|e| DrmDeviceError::OpenFailed(e.to_string()))
    }

    /// Transitional surface constructor; remove when native output ownership is wired.
    pub(crate) fn create_kms_surface(&mut self, crtc: crtc::Handle, mode: Mode, connectors: &[connector::Handle]) -> Result<DrmSurface, DrmDeviceError> {
        self.device.create_surface(crtc, mode, connectors)
            .map_err(|e| DrmDeviceError::OpenFailed(format!("transitional DRM surface creation failed: {e}")))
    }

    pub(crate) fn recreate_surface(&mut self, recovery: crate::drm::surfaces::DrmSurfaceRecovery) -> Result<DrmSurface, DrmDeviceError> {
        self.create_kms_surface(recovery.crtc, recovery.mode, &[recovery.connector])
    }
}
