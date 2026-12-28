// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{error::Error, fmt, io, path::PathBuf};

#[derive(Debug)]
pub enum DrmDiscoveryError {
    Udev(io::Error),
    InvalidDeviceIdentity(PathBuf),
    Io { path: PathBuf, source: io::Error },
}

impl fmt::Display for DrmDiscoveryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Udev(error) => write!(formatter, "Unable to enumerate DRM devices: {error}"),
            Self::InvalidDeviceIdentity(path) => {
                write!(
                    formatter,
                    "DRM card node has no valid kernel identity: {}",
                    path.display()
                )
            }
            Self::Io { path, source } => {
                write!(
                    formatter,
                    "Unable to inspect DRM card node {}: {source}",
                    path.display()
                )
            }
        }
    }
}

impl Error for DrmDiscoveryError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Udev(error) => Some(error),
            Self::Io { source, .. } => Some(source),
            Self::InvalidDeviceIdentity(_) => None,
        }
    }
}

impl From<io::Error> for DrmDiscoveryError {
    fn from(error: io::Error) -> Self {
        Self::Udev(error)
    }
}
