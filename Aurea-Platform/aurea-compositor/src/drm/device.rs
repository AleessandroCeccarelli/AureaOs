// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM device owner and narrowly scoped lifecycle/native/legacy adapters.

mod error;
mod lifecycle;
mod native;
mod legacy;

use std::path::{Path, PathBuf};

use aurea_session::SessionDevice;
use aurea_kms::DrmDeviceLifecycle;
use smithay::backend::drm::DrmDevice as SmithayDrmDevice;

use crate::drm::DrmSession;

pub use error::DrmDeviceError;

/// Owns the libseat registration and the transitional device adapter.
pub struct DrmDevice {
    pub(super) device: SmithayDrmDevice,
    pub(super) device_path: PathBuf,
    pub(super) identity: aurea_drm::DrmDeviceIdentity,
    pub(super) session_device: Option<SessionDevice>,
    pub(super) lifecycle: DrmDeviceLifecycle,
}

    /// Returns the AureaOS-owned identity resolved from the kernel device number.
    ///
    /// The device path is only used to read the kernel's `st_rdev`; it is not
    /// retained as the identity because DRM card indices can change.
    pub fn identity(&self) -> Result<aurea_drm::DrmDeviceIdentity, DrmDeviceError> {
        Ok(self.identity)
    }

    /// Returns the device path supplied by Udev when this DRM device was opened.
    ///
    /// This path is useful for resolving the GPU's sysfs identity. It is not
    /// itself a persistent hardware identifier because `/dev/dri/cardN` may change.
    pub fn device_path(&self) -> &Path {
        &self.device_path
    }

    /// Returns the transitional Udev/Smithay node key derived from AureaOS identity.
    ///
    /// The kernel device number is captured by AureaOS at acquisition. Smithay
    /// is not consulted to identify the opened device.
    pub fn node(&self) -> Result<DrmNode, DrmDeviceError> {
        DrmNode::from_dev_id(self.identity.device_number())
            .map_err(|error| DrmDeviceError::OpenFailed(error.to_string()))
    }

    /// Creates a transitional DRM surface for the selected connector and CRTC.
    ///
    /// This is deliberately the only surface-construction entry point exposed
    /// by the device owner. The returned Smithay type is still temporary
    /// migration state; callers must not access the underlying Smithay device
    /// or use it for discovery, routing, or session ownership.
    pub(crate) fn create_kms_surface(
        &mut self,
        crtc: drm::control::crtc::Handle,
        mode: drm::control::Mode,
        connectors: &[drm::control::connector::Handle],
    ) -> Result<smithay::backend::drm::DrmSurface, DrmDeviceError> {
        self.device
            .create_surface(crtc, mode, connectors)
            .map_err(|error| DrmDeviceError::OpenFailed(format!(
                "failed to create transitional DRM surface: {error}"
            )))
    }

    /// Recreates a KMS surface after a failed transitional presenter handoff.
    ///
    /// DrmSurface is not Clone and the legacy presenter consumes it. Recovery
    /// therefore rebuilds the assignment through the same narrow constructor.
    pub(crate) fn recreate_surface(
        &mut self,
        recovery: crate::drm::surfaces::DrmSurfaceRecovery,
    ) -> Result<smithay::backend::drm::DrmSurface, DrmDeviceError> {
        self.create_kms_surface(recovery.crtc, recovery.mode, &[recovery.connector])
            .map_err(|error| DrmDeviceError::OpenFailed(format!(
                "failed to restore transferred KMS surface: {error}"
            )))
    }

    /// Duplicates the session-owned DRM descriptor for a platform adapter.
    ///
    /// The duplicate shares the kernel file description but has independent
    /// descriptor lifetime. Aurea Session remains the authority that opened
    /// and closes the registered device.
    pub fn try_clone_session_fd(&self) -> Result<OwnedFd, DrmDeviceError> {
        self.session_device
            .as_ref()
            .ok_or_else(|| DrmDeviceError::CloseFailed(
                "AureaOS session registration is missing".into(),
            ))?
            .try_clone_fd()
            .map_err(|error| DrmDeviceError::OpenFailed(error.to_string()))
    }

    /// Creates an Aurea KMS view over a descriptor cloned from the
    /// authoritative Aurea Session registration.
    ///
    /// The returned adapter uses the native DRM UAPI implementation in
    /// `aurea-kms`; it does not transfer session ownership or open a second
    /// device node. Its descriptor clone must be dropped before
    /// `close()` is allowed to close the session registration.
    pub fn native_kms_device(&self) -> Result<LinuxDrmDevice<OwnedFd>, DrmDeviceError> {
        let descriptor = self.try_clone_session_fd()?;
        let identity = self.identity()?;
        Ok(LinuxDrmDevice::from_session_descriptor(descriptor, identity))
    }

    /// Closes this libseat-owned DRM descriptor through the session API.
    ///
    /// The notifier, surfaces, GBM allocators, and EGL renderer must already
    /// have been dropped so this is the final strong reference to the FD.
    pub(crate) fn close(mut self, session: &DrmSession) -> Result<(), DrmDeviceError> {
        self.lifecycle.begin_close().map_err(|error| {
            DrmDeviceError::CloseFailed(format!("AureaOS DRM lifecycle refused device closure: {error}"))
        })?;
        let Self {
            device,
            session_device,
            device_path: _,
            identity: _,
            lifecycle: mut lifecycle,
        } = self;
        let registration = session_device.ok_or_else(|| {
            DrmDeviceError::CloseFailed("AureaOS session registration is missing".into())
        })?;

        // Drop the transitional adapter and its duplicated DRM descriptor
        // before asking Aurea Session to close the authoritative registration.
        drop(device);
        session
            .with_session(|session| session.close_device(registration))
            .map_err(|error| DrmDeviceError::CloseFailed(error.to_string()))?;
        lifecycle.closed().map_err(|error| {
            DrmDeviceError::CloseFailed(format!("AureaOS DRM lifecycle could not complete closure: {error}"))
        })
    }

    /// Records a live dependent resource in the AureaOS device lifecycle.
    pub(crate) fn acquire_resource(
        &mut self,
        resource: DrmDeviceResource,
    ) -> Result<(), DrmDeviceError> {
        self.lifecycle.acquire(resource).map_err(|error| {
            DrmDeviceError::OpenFailed(format!(
                "AureaOS DRM resource acquisition was rejected: {error}"
            ))
        })
    }

    /// Releases a dependent resource after its owner has been destroyed.
    pub(crate) fn release_resource(
        &mut self,
        resource: DrmDeviceResource,
    ) -> Result<(), DrmDeviceError> {
        self.lifecycle.release(resource).map_err(|error| {
            DrmDeviceError::CloseFailed(format!(
                "AureaOS DRM resource release was rejected: {error}"
            ))
        })
    }

    /// Returns whether the DRM device is active.
    pub fn is_active(&self) -> bool {
        self.lifecycle.phase() == DrmDevicePhase::Open && self.session_device.is_some()
    }
impl DrmDevice {
    /// Returns the canonical AureaOS DRM identity captured from the kernel.
    pub fn identity(&self) -> Result<aurea_drm::DrmDeviceIdentity, DrmDeviceError> {
        Ok(self.identity)
    }

    /// Returns the device path supplied by Udev at acquisition time.
    pub fn device_path(&self) -> &Path {
        &self.device_path
    }
}
