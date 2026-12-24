// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM device discovery and KMS handle lifecycle with AureaOS session ownership.

use std::{error::Error, fmt, os::fd::OwnedFd, path::{Path, PathBuf}};

use smithay::backend::drm::DrmNode;
use smithay::{
    backend::drm::{DrmDevice as SmithayDrmDevice, DrmDeviceFd, DrmDeviceNotifier},
    utils::DeviceFd,
};

use aurea_session::SessionDevice;
use aurea_kms::LinuxDrmDevice;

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

    /// The DRM device could not be activated.
    ActivationFailed(String),

    /// The DRM device could not be closed through its owning session.
    CloseFailed(String),

    /// The DRM notifier was already transferred.
    NotifierAlreadyTransferred,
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
            Self::ActivationFailed(message) => {
                write!(formatter, "Failed to activate DRM device: {message}")
            }
            Self::CloseFailed(message) => {
                write!(
                    formatter,
                    "Failed to close DRM device through libseat: {message}"
                )
            }
            Self::NotifierAlreadyTransferred => {
                formatter.write_str("The DRM device notifier was already transferred")
            }
        }
    }
}

impl Error for DrmDeviceError {}

/// Owns the KMS handle, notifier, and AureaOS session registration.
pub struct DrmDevice {
    device: SmithayDrmDevice,
    device_path: PathBuf,
    notifier: Option<DrmDeviceNotifier>,
    session_device: Option<SessionDevice>,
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

        let fd: OwnedFd = match session_device.try_clone_fd() {
            Ok(fd) => fd,
            Err(error) => {
                let message = error.to_string();
                let _ = session.with_session(|session| session.close_device(session_device));
                return Err(DrmDeviceError::OpenFailed(message));
            }
        };

        let device_fd = DrmDeviceFd::new(DeviceFd::from(fd));

        let (device, notifier) = match SmithayDrmDevice::new(device_fd, true) {
            Ok(opened) => opened,
            Err(error) => {
                let _ = session.with_session(|session| session.close_device(session_device));
                return Err(DrmDeviceError::OpenFailed(error.to_string()));
            }
        };

        Ok(Self {
            device,
            device_path: device_path.to_path_buf(),
            notifier: Some(notifier),
            session_device: Some(session_device),
        })
    }

    /// Returns a reference to the underlying Smithay DRM device.
    pub fn device(&self) -> &SmithayDrmDevice {
        &self.device
    }

    /// Returns the AureaOS-owned identity resolved from the kernel device number.
    ///
    /// The device path is only used to read the kernel's `st_rdev`; it is not
    /// retained as the identity because DRM card indices can change.
    pub fn identity(&self) -> Result<aurea_drm::DrmDeviceIdentity, DrmDeviceError> {
        aurea_drm::DrmDeviceIdentity::from_device_path(&self.device_path)
            .ok_or_else(|| DrmDeviceError::OpenFailed(format!(
                "unable to resolve kernel DRM identity for {}",
                self.device_path.display()
            )))
    }

    /// Returns the device path supplied by Udev when this DRM device was opened.
    ///
    /// This path is useful for resolving the GPU's sysfs identity. It is not
    /// itself a persistent hardware identifier because `/dev/dri/cardN` may change.
    pub fn device_path(&self) -> &Path {
        &self.device_path
    }

    /// Returns Smithay's canonical identity for this opened DRM device.
    pub fn node(&self) -> Result<DrmNode, DrmDeviceError> {
        DrmNode::from_dev_id(self.device.device_id())
            .map_err(|error| DrmDeviceError::OpenFailed(error.to_string()))
    }

    /// Returns a mutable reference to the underlying Smithay DRM device.
    pub fn device_mut(&mut self) -> &mut SmithayDrmDevice {
        &mut self.device
    }

    /// Recreates a KMS surface after a failed Smithay presenter handoff.
    ///
    /// DrmSurface is not Clone and DrmCompositor::new consumes it. The
    /// transfer therefore retains only the original routing configuration;
    /// this method rebuilds that surface while the same libseat-owned DRM
    /// device is still active.
    pub(crate) fn recreate_surface(
        &mut self,
        recovery: crate::drm::surfaces::DrmSurfaceRecovery,
    ) -> Result<smithay::backend::drm::DrmSurface, DrmDeviceError> {
        self.device
            .create_surface(recovery.crtc, recovery.mode, &[recovery.connector])
            .map_err(|error| {
                DrmDeviceError::OpenFailed(format!(
                    "failed to restore transferred KMS surface: {error}"
                ))
            })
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

    /// Returns a reference to the DRM device file descriptor.
    pub fn fd(&self) -> &DrmDeviceFd {
        self.device.device_fd()
    }

    /// Transfers the DRM event notifier to the Calloop event loop.
    ///
    /// This can only be called once.
    pub fn take_notifier(&mut self) -> Result<DrmDeviceNotifier, DrmDeviceError> {
        self.notifier
            .take()
            .ok_or(DrmDeviceError::NotifierAlreadyTransferred)
    }

    /// Pauses the DRM device.
    pub fn pause(&mut self) {
        self.device.pause();
    }

    /// Reactivates the DRM device.
    ///
    /// Connectors are reset when the device is reactivated.
    pub fn activate(&mut self) -> Result<(), DrmDeviceError> {
        self.device
            .activate(true)
            .map_err(|error| DrmDeviceError::ActivationFailed(error.to_string()))
    }

    /// Closes this libseat-owned DRM descriptor through the session API.
    ///
    /// The notifier, surfaces, GBM allocators, and EGL renderer must already
    /// have been dropped so this is the final strong reference to the FD.
    pub(crate) fn close(mut self, session: &DrmSession) -> Result<(), DrmDeviceError> {
        let registration = self.session_device.take().ok_or_else(|| {
            DrmDeviceError::CloseFailed("AureaOS session registration is missing".into())
        })?;
        drop(self);
        session
            .with_session(|session| session.close_device(registration))
            .map_err(|error| DrmDeviceError::CloseFailed(error.to_string()))
    }

    /// Returns whether the DRM device is active.
    pub fn is_active(&self) -> bool {
        self.device.is_active()
    }
}
