// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Fontconfig Backend
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{error::Error, fmt, io, path::PathBuf};

#[derive(Debug)]
pub enum FontconfigDiscoveryError {
    Fontconfig(String),
    InvalidMetadata(&'static str),
    InvalidPath(PathBuf),
    EmptyFontFile(PathBuf),
    NonRegularFile(PathBuf),
    FileTooLarge(PathBuf),
    OwnershipUnknown(PathBuf),
    ResourceLimit,
    Io { path: PathBuf, source: io::Error },
}

impl fmt::Display for FontconfigDiscoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fontconfig(message) => write!(f, "Fontconfig discovery failed: {message}"),
            Self::InvalidMetadata(field) => {
                write!(f, "Fontconfig returned invalid {field} metadata")
            }
            Self::InvalidPath(path) => write!(f, "Invalid font path: {}", path.display()),
            Self::EmptyFontFile(path) => write!(f, "Font source is empty: {}", path.display()),
            Self::NonRegularFile(path) => {
                write!(f, "Font source is not a regular file: {}", path.display())
            }
            Self::FileTooLarge(path) => write!(
                f,
                "Font source exceeds the per-file limit: {}",
                path.display()
            ),
            Self::OwnershipUnknown(path) => write!(
                f,
                "Unable to establish RPM ownership for user font candidate: {}",
                path.display()
            ),
            Self::ResourceLimit => {
                f.write_str("Fontconfig inventory exceeds the configured resource limit")
            }
            Self::Io { path, source } => {
                write!(f, "Unable to read font source {}: {source}", path.display())
            }
        }
    }
}

impl Error for FontconfigDiscoveryError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<fontconfig::FontconfigError> for FontconfigDiscoveryError {
    fn from(error: fontconfig::FontconfigError) -> Self {
        Self::Fontconfig(error.to_string())
    }
}
