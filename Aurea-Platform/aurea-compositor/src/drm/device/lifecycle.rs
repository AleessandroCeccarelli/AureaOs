// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Acquisition, activation and closure of the libseat-owned DRM device.

use std::{os::fd::OwnedFd, path::Path};

use smithay::{backend::drm::{DrmDevice as SmithayDrmDevice, DrmDeviceFd}, utils::DeviceFd};
use aurea_kms::DrmDeviceLifecycle;

use super::{DrmDevice, DrmDeviceError};
use crate::drm::DrmSession;

impl DrmDevice {
    /// Discovers and opens the primary GPU for the specified seat.
    pub fn open_primary(session: &mut DrmSession, seat: &str) -> Result<Self, DrmDeviceError> {
        let path = crate::drm::primary_gpu::discover_primary_gpu(seat)
            .map_err(|error| DrmDeviceError::DiscoveryFailed(error.to_string()))?
            .ok_or(DrmDeviceError::NoDevice)?;
        Self::open(session, &path)
    }

    /// Opens a DRM device through the active AureaOS session.
    pub fn open(session: &mut DrmSession, path: impl AsRef<Path>) -> Result<Self, DrmDeviceError> {
        let path = path.as_ref();
        if !path.is_absolute() {
            return Err(DrmDeviceError::InvalidDevicePath(path.to_path_buf()));
        }
        if !session.is_active() {
            return Err(DrmDeviceError::SessionInactive);
        }
        let registration = session.with_session(|s| s.open_device(path))
            .map_err(|e| DrmDeviceError::OpenFailed(e.to_string()))?;
        let identity = match aurea_drm::DrmDeviceIdentity::from_device_path(path) {
            Ok(Some(identity)) => identity,
            Ok(None) => {
                let _ = session.with_session(|s| s.close_device(registration));
                return Err(DrmDeviceError::OpenFailed(format!("invalid zero DRM device number for {}", path.display())));
            }
            Err(error) => {
                let _ = session.with_session(|s| s.close_device(registration));
                return Err(DrmDeviceError::OpenFailed(format!("cannot read DRM identity for {}: {error}", path.display())));
            }
        };
        let fd: OwnedFd = match registration.try_clone_fd() {
            Ok(fd) => fd,
            Err(error) => {
                let _ = session.with_session(|s| s.close_device(registration));
                return Err(DrmDeviceError::OpenFailed(error.to_string()));
            }
        };
        let device_fd = DrmDeviceFd::new(DeviceFd::from(fd));
        let (device, _notifier) = match SmithayDrmDevice::new(device_fd, true) {
            Ok(opened) => opened,
            Err(error) => {
                let _ = session.with_session(|s| s.close_device(registration));
                return Err(DrmDeviceError::OpenFailed(error.to_string()));
            }
        };
        let mut lifecycle = DrmDeviceLifecycle::new();
        if let Err(error) = lifecycle.open() {
            drop(device);
            let _ = session.with_session(|s| s.close_device(registration));
            return Err(DrmDeviceError::OpenFailed(format!("cannot enter AureaOS DRM lifecycle: {error}")));
        }
        Ok(Self {
            device,
            device_path: path.to_path_buf(),
            identity,
            session_device: Some(registration),
            lifecycle,
        })
    }

    /// Closes the device only after all dependent resources have been released.
    pub(crate) fn close(self, session: &DrmSession) -> Result<(), DrmDeviceError> {
        self.lifecycle.begin_close().map_err(|e| DrmDeviceError::CloseFailed(format!("DRM lifecycle refused closure: {e}")))?;
        let Self { device, session_device, lifecycle: mut lifecycle, .. } = self;
        let registration = session_device.ok_or_else(|| DrmDeviceError::CloseFailed("session registration missing".into()))?;
        drop(device);
        session.with_session(|s| s.close_device(registration))
            .map_err(|e| DrmDeviceError::CloseFailed(e.to_string()))?;
        lifecycle.closed().map_err(|e| DrmDeviceError::CloseFailed(format!("DRM lifecycle closure failed: {e}")))
    }

    pub fn is_active(&self) -> bool {
        self.lifecycle.phase() == aurea_kms::DrmDevicePhase::Open && self.session_device.is_some()
    }
}
