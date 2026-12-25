// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed failures for DRM device orchestration.

use std::{error::Error, fmt, path::PathBuf};

use aurea_drm::{DrmDeviceIdentity, DrmDeviceRegistryError};
use aurea_kms::DrmDeviceLifecycleError;
use aurea_session::SessionError;

#[derive(Debug)]
pub enum DrmDeviceManagerError {
    Session(SessionError),
    Registry(DrmDeviceRegistryError),
    Lifecycle(DrmDeviceLifecycleError),
    Io(std::io::Error),
    DeviceIdentityUnavailable(PathBuf),
    DeviceIdentityMismatch {
        expected: DrmDeviceIdentity,
        actual: DrmDeviceIdentity,
    },
    UnknownDevice(DrmDeviceIdentity),
    DeviceAlreadyOpen(DrmDeviceIdentity),
    SessionInactive,
}

impl fmt::Display for DrmDeviceManagerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Session(error) => write!(formatter, "Session operation failed: {error}"),
            Self::Registry(error) => write!(formatter, "DRM registry operation failed: {error}"),
            Self::Lifecycle(error) => write!(formatter, "DRM lifecycle operation failed: {error}"),
            Self::Io(error) => write!(formatter, "DRM device inspection failed: {error}"),
            Self::DeviceIdentityUnavailable(path) => {
                write!(formatter, "Unable to resolve DRM identity for {}", path.display())
            }
            Self::DeviceIdentityMismatch { expected, actual } => {
                write!(formatter, "Opened DRM identity {actual} does not match discovered identity {expected}")
            }
            Self::UnknownDevice(identity) => write!(formatter, "Unknown DRM device: {identity}"),
            Self::DeviceAlreadyOpen(identity) => write!(formatter, "DRM device is already open: {identity}"),
            Self::SessionInactive => formatter.write_str("Cannot acquire a DRM device while the session is inactive"),
        }
    }
}

impl Error for DrmDeviceManagerError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Session(error) => Some(error),
            Self::Registry(error) => Some(error),
            Self::Lifecycle(error) => Some(error),
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<SessionError> for DrmDeviceManagerError {
    fn from(error: SessionError) -> Self { Self::Session(error) }
}
impl From<DrmDeviceRegistryError> for DrmDeviceManagerError {
    fn from(error: DrmDeviceRegistryError) -> Self { Self::Registry(error) }
}
impl From<DrmDeviceLifecycleError> for DrmDeviceManagerError {
    fn from(error: DrmDeviceLifecycleError) -> Self { Self::Lifecycle(error) }
}
impl From<std::io::Error> for DrmDeviceManagerError {
    fn from(error: std::io::Error) -> Self { Self::Io(error) }
}
