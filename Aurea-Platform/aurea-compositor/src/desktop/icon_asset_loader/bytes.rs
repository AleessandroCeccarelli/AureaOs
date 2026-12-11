// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Exact-size, bounded reads for generated RGBA8 artwork.

use std::{fs, io::Read};

use super::DesktopIconAssetLoadError;

/// Reads exactly the descriptor-sized payload without trusting metadata.
///
/// The extra byte detects a file that grows between metadata inspection and the
/// read. The bounded reader also prevents an unexpectedly replaced asset from
/// causing an unbounded allocation.
pub(super) fn read_asset_bytes(
    file: fs::File,
    expected_len: u64,
) -> Result<Vec<u8>, DesktopIconAssetLoadError> {
    let capacity = usize::try_from(expected_len)
        .map_err(|_| DesktopIconAssetLoadError::InvalidRelativePath)?;
    let mut bytes = Vec::with_capacity(capacity);
    file.take(expected_len.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(DesktopIconAssetLoadError::Io)?;

    let actual_len = bytes.len() as u64;
    if actual_len != expected_len {
        return Err(DesktopIconAssetLoadError::UnexpectedFileLength {
            expected: expected_len,
            actual: actual_len,
        });
    }

    Ok(bytes)
}
