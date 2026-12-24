// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM device discovery and KMS handle lifecycle with AureaOS session ownership.

use std::{error::Error, fmt, os::fd::OwnedFd, path::{Path, PathBuf}};

use smithay::backend::drm::DrmNode;
use smithay::{
    backend::drm::{DrmDevice as SmithayDrmDevice, DrmDeviceFd},
    utils::DeviceFd,
};

use aurea_session::SessionDevice;
use aurea_kms::{DrmDeviceLifecycle, DrmDevicePhase, DrmDeviceResource, LinuxDrmDevice};

use crate::drm::DrmSession;

/// Error returned while discovering or managing a DRM device.
#[derive(Debug)]
pub enum DrmDeviceError {
    /// No primary DRM device could be discovered.
    NoDevice,

    /// The libseat session is not active.
    SessionInactive,

    /// The specified device path is invalid.
    InvalidDevicePath(PathBuf),

    /// DRM device discovery failed.
    DiscoveryFailed(String),

    /// The DRM device could not be opened or initialized.
    OpenFailed(String),


    /// The DRM device could not be closed through its owning session.
    CloseFailed(String),

}

impl fmt::Display for DrmDeviceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDevice => formatter.write_str("No primary DRM device was found"),
            Self::SessionInactive => {
                formatter.write_str("Cannot open DRM device: session is inactive")
            }
            Self::InvalidDevicePath(path) => {
                write!(formatter, "Invalid DRM device path: {}", path.display())
            }
            Self::DiscoveryFailed(message) => {
                write!(formatter, "Failed to discover DRM device: {message}")
            }
            Self::OpenFailed(message) => {
                write!(
                    formatter,
                    "Failed to open or initialize DRM device: {message}"
                )
            }
            Self::CloseFailed(message) => {
                write!(
                    formatter,
                    "Failed to close DRM device through libseat: {message}"
                )
            }
        }
    }
}

impl Error for DrmDeviceError {}

/// Owns the transitional DRM adapter and AureaOS session registration.
pub struct DrmDevice {
    device: SmithayDrmDevice,
    device_path: PathBuf,
    identity: aurea_drm::DrmDeviceIdentity,
    session_device: Option<SessionDevice>,
    /// AureaOS-owned admission state for this device registration.
    lifecycle: DrmDeviceLifecycle,
}

impl DrmDevice {
    /// Discovers and opens the primary GPU for the specified seat.
    pub fn open_primary(session: &mut DrmSession, seat: &str) -> Result<Self, DrmDeviceError> {
        let device_path = super::primary_gpu::discover_primary_gpu(seat)
            .map_err(|error| DrmDeviceError::DiscoveryFailed(error.to_string()))?
            .ok_or(DrmDeviceError::NoDevice)?;

        Self::open(session, &device_path)
    }

    /// Opens and initializes a DRM device through the active libseat session.
    pub fn open(
        session: &mut DrmSession,
        device_path: impl AsRef<Path>,
    ) -> Result<Self, DrmDeviceError> {
        let device_path = device_path.as_ref();

        if !device_path.is_absolute() {
            return Err(DrmDeviceError::InvalidDevicePath(device_path.to_path_buf()));
        }

        if !session.is_active() {
            return Err(DrmDeviceError::SessionInactive);
        }

        let session_device = session
            .with_session(|session| session.open_device(device_path))
            .map_err(|error| DrmDeviceError::OpenFailed(error.to_string()))?;

        let identity = match aurea_drm::DrmDeviceIdentity::from_device_path(device_path) {
            Ok(Some(identity)) => identity,
            Ok(None) => {
                let _ = session.with_session(|session| session.close_device(session_device));
                return Err(DrmDeviceError::OpenFailed(format!(
                    "kernel returned an invalid zero DRM device number for {}",
                    device_path.display()
                )));
            }
            Err(error) => {
                let _ = session.with_session(|session| session.close_device(session_device));
                return Err(DrmDeviceError::OpenFailed(format!(
                    "unable to read kernel DRM identity for {}: {error}",
                    device_path.display()
                )));
            }
        };

        let fd: OwnedFd = match session_device.try_clone_fd() {
            Ok(fd) => fd,
            Err(error) => {
                let message = error.to_string();
                let _ = session.with_session(|session| session.close_device(session_device));
                return Err(DrmDeviceError::OpenFailed(message));
            }
        };

        let device_fd = DrmDeviceFd::new(DeviceFd::from(fd));

        let (device, _legacy_notifier) = match SmithayDrmDevice::new(device_fd, true) {
            Ok(opened) => opened,
            Err(error) => {
                let _ = session.with_session(|session| session.close_device(session_device));
                return Err(DrmDeviceError::OpenFailed(error.to_string()));
            }
        };

        let mut lifecycle = DrmDeviceLifecycle::new();
        if let Err(error) = lifecycle.open() {
            // The adapter owns a cloned descriptor. Release it before closing
            // the authoritative libseat registration, including this rollback.
            drop(device);
            let _ = session.with_session(|session| session.close_device(session_device));
            return Err(DrmDeviceError::OpenFailed(format!(
                "cannot enter AureaOS DRM device lifecycle: {error}"
            )));
        }

        Ok(Self {
            device,
            device_path: device_path.to_path_buf(),
            identity,
            session_device: Some(session_device),
            lifecycle,
        })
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
}
