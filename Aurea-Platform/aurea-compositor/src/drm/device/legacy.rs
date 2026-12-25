// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Isolated compatibility adapter for the remaining Smithay DRM surface path.
//! Native discovery, session policy, identity and KMS resource ownership must
//! not be implemented here.

use std::os::fd::OwnedFd;

use drm::control::{connector, crtc, Mode};
use smithay::{
    backend::drm::{DrmDevice as SmithayDrmDevice, DrmDeviceFd, DrmNode, DrmSurface},
    utils::DeviceFd,
};

use super::{DrmDevice, DrmDeviceError};

pub(super) struct LegacyDrmAdapter {
    device: SmithayDrmDevice,
}

impl LegacyDrmAdapter {
    pub(super) fn open(descriptor: OwnedFd) -> Result<Self, String> {
        let device_fd = DrmDeviceFd::new(DeviceFd::from(descriptor));
        let (device, _notifier) =
            SmithayDrmDevice::new(device_fd, true).map_err(|error| error.to_string())?;
        Ok(Self { device })
    }

    fn create_surface(
        &mut self,
        crtc: crtc::Handle,
        mode: Mode,
        connectors: &[connector::Handle],
    ) -> Result<DrmSurface, DrmDeviceError> {
        self.device.create_surface(crtc, mode, connectors).map_err(|error| {
            DrmDeviceError::OpenFailed(format!("transitional DRM surface creation failed: {error}"))
        })
    }

    fn node(identity: aurea_drm::DrmDeviceIdentity) -> Result<DrmNode, DrmDeviceError> {
        DrmNode::from_dev_id(identity.device_number())
            .map_err(|error| DrmDeviceError::OpenFailed(error.to_string()))
    }
}

impl DrmDevice {
    /// Transitional node key for call sites not yet migrated to DrmDeviceIdentity.
    pub fn node(&self) -> Result<DrmNode, DrmDeviceError> {
        LegacyDrmAdapter::node(self.identity)
    }

    /// Transitional surface constructor; remove when native output ownership is wired.
    pub(crate) fn create_kms_surface(
        &mut self,
        crtc: crtc::Handle,
        mode: Mode,
        connectors: &[connector::Handle],
    ) -> Result<DrmSurface, DrmDeviceError> {
        self.legacy.create_surface(crtc, mode, connectors)
    }

    pub(crate) fn recreate_surface(
        &mut self,
        recovery: crate::drm::surfaces::DrmSurfaceRecovery,
    ) -> Result<DrmSurface, DrmDeviceError> {
        self.create_kms_surface(recovery.crtc, recovery.mode, &[recovery.connector])
    }
}
