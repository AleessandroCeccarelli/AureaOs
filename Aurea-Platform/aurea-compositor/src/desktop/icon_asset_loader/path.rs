// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Normalized path validation and canonical asset-root confinement.

use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use super::{DesktopIconAssetDescriptor, DesktopIconAssetLoadError};

/// Resolves a descriptor to a canonical file and its exact expected RGBA8 length.
pub(super) fn resolve_asset_path(
    asset_root: &Path,
    descriptor: &DesktopIconAssetDescriptor,
) -> Result<(PathBuf, u64), DesktopIconAssetLoadError> {
    let relative_path = Path::new(&descriptor.relative_path);
    if relative_path.as_os_str().is_empty()
        || relative_path.is_absolute()
        || relative_path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
        || descriptor.key.pixel_size == 0
        || descriptor.key.pixel_size > 256
    {
        return Err(DesktopIconAssetLoadError::InvalidRelativePath);
    }

    let expected_len = u64::from(descriptor.key.pixel_size)
        .checked_mul(u64::from(descriptor.key.pixel_size))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(DesktopIconAssetLoadError::InvalidRelativePath)?;

    let canonical_root = fs::canonicalize(asset_root).map_err(DesktopIconAssetLoadError::Io)?;
    let candidate = canonical_root.join(relative_path);
    let canonical_asset = fs::canonicalize(candidate).map_err(DesktopIconAssetLoadError::Io)?;
    if !canonical_asset.starts_with(&canonical_root) {
        return Err(DesktopIconAssetLoadError::AssetOutsideRoot);
    }

    let metadata = fs::metadata(&canonical_asset).map_err(DesktopIconAssetLoadError::Io)?;
    let actual_len = metadata.len();
    if actual_len != expected_len {
        return Err(DesktopIconAssetLoadError::UnexpectedFileLength {
            expected: expected_len,
            actual: actual_len,
        });
    }

    Ok((canonical_asset, expected_len))
}
