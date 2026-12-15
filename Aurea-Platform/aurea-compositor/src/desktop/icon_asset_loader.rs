// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates bounded loading of approved desktop icon assets.

use std::{error::Error, fmt, fs, path::Path};

use crate::render::shm_buffer::{ShmBufferError, ShmBufferSnapshot};

use super::{DesktopIconAssetDescriptor, DesktopIconTextureKey};

mod bytes;
mod path;

use bytes::read_asset_bytes;
use path::resolve_asset_path;

/// Failure while resolving or validating a generated desktop icon asset.
#[derive(Debug)]
pub(crate) enum DesktopIconAssetLoadError {
    InvalidRelativePath,
    AssetOutsideRoot,
    UnexpectedFileLength { expected: u64, actual: u64 },
    Io(std::io::Error),
    InvalidPixels(ShmBufferError),
}

impl fmt::Display for DesktopIconAssetLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRelativePath => {
                formatter.write_str("Desktop icon asset path must be relative and normalized")
            }
            Self::AssetOutsideRoot => {
                formatter.write_str("Desktop icon asset resolves outside its asset root")
            }
            Self::UnexpectedFileLength { expected, actual } => write!(
                formatter,
                "Desktop icon RGBA8 asset has {actual} bytes; expected exactly {expected}"
            ),
            Self::Io(error) => write!(formatter, "Unable to read desktop icon asset: {error}"),
            Self::InvalidPixels(error) => {
                write!(formatter, "Desktop icon RGBA8 asset is invalid: {error}")
            }
        }
    }
}

impl Error for DesktopIconAssetLoadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::InvalidPixels(error) => Some(error),
            Self::InvalidRelativePath
            | Self::AssetOutsideRoot
            | Self::UnexpectedFileLength { .. } => None,
        }
    }
}

/// Reads one generated RGBA8 asset beneath an explicit runtime asset directory.
///
/// The caller owns the asset-root policy and should call this outside the frame
/// loop. This function never consults the process working directory. It rejects
/// non-normal relative paths, symlink escapes and files whose length does not
/// exactly match the descriptor before allocating their contents.
pub(crate) fn load_desktop_icon_snapshot(
    asset_root: &Path,
    descriptor: &DesktopIconAssetDescriptor,
) -> Result<(DesktopIconTextureKey, ShmBufferSnapshot), DesktopIconAssetLoadError> {
    let (canonical_asset, expected_len) = resolve_asset_path(asset_root, descriptor)?;
    let file = fs::File::open(&canonical_asset).map_err(DesktopIconAssetLoadError::Io)?;
    let bytes = read_asset_bytes(file, expected_len)?;
    let snapshot = descriptor
        .snapshot(&bytes)
        .map_err(DesktopIconAssetLoadError::InvalidPixels)?;

    Ok(snapshot)
}

#[cfg(test)]
#[path = "../../tests/unit/desktop/icon_asset_loader_tests.rs"]
mod tests;
