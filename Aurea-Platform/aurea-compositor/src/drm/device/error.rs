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

use std::{error::Error, fmt, path::PathBuf};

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
