// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Error vocabulary for the AureaOS DRM device owner.

use std::{error::Error, fmt, path::PathBuf};

/// Error returned while discovering or managing a DRM device.
#[derive(Debug)]
pub enum DrmDeviceError {
    NoDevice,
    SessionInactive,
    InvalidDevicePath(PathBuf),
    DiscoveryFailed(String),
    OpenFailed(String),
    CloseFailed(String),
}

impl fmt::Display for DrmDeviceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDevice => formatter.write_str("No primary DRM device was found"),
            Self::SessionInactive => formatter.write_str("Cannot open DRM device: session is inactive"),
            Self::InvalidDevicePath(path) => write!(formatter, "Invalid DRM device path: {}", path.display()),
            Self::DiscoveryFailed(message) => write!(formatter, "Failed to discover DRM device: {message}"),
            Self::OpenFailed(message) => write!(formatter, "Failed to open or initialize DRM device: {message}"),
            Self::CloseFailed(message) => write!(formatter, "Failed to close DRM device through libseat: {message}"),
        }
    }
}

impl Error for DrmDeviceError {}
