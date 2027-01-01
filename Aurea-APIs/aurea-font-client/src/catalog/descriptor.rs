// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Font Catalog Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validation and bounded reading of transferred immutable font descriptors.

use std::{
    fs::File,
    io::Read,
    os::fd::{AsRawFd, OwnedFd},
};

use aurea_desktop_api::fonts::FontCatalogError;

use crate::MAX_FACE_BYTES;

const REQUIRED_SEALS: libc::c_int =
    libc::F_SEAL_WRITE | libc::F_SEAL_GROW | libc::F_SEAL_SHRINK | libc::F_SEAL_SEAL;

/// Validates read-only access and all required memfd seals before reading the
/// exact advertised payload length. The extra byte detects length mismatches.
pub(crate) fn read_sealed_face(
    descriptor: OwnedFd,
    byte_length: u64,
) -> Result<Vec<u8>, FontCatalogError> {
    if byte_length == 0 || byte_length > MAX_FACE_BYTES {
        return Err(FontCatalogError::ResourceLimit);
    }

    // SAFETY: fcntl only inspects flags/seals for this live, owned descriptor.
    let access_flags = unsafe { libc::fcntl(descriptor.as_raw_fd(), libc::F_GETFL) };
    if access_flags < 0 || access_flags & libc::O_ACCMODE != libc::O_RDONLY {
        return Err(FontCatalogError::InvalidRequest);
    }

    // SAFETY: F_GET_SEALS reads the kernel seal mask without changing the FD.
    let seals = unsafe { libc::fcntl(descriptor.as_raw_fd(), libc::F_GET_SEALS) };
    if seals < 0 || seals & REQUIRED_SEALS != REQUIRED_SEALS {
        return Err(FontCatalogError::InvalidRequest);
    }

    let file = File::from(descriptor);
    let mut bytes = Vec::with_capacity(byte_length as usize);
    let mut limited = file.take(byte_length.saturating_add(1));
    limited
        .read_to_end(&mut bytes)
        .map_err(|_| FontCatalogError::NotAvailable)?;
    if bytes.len() as u64 != byte_length {
        return Err(FontCatalogError::InvalidRequest);
    }
    Ok(bytes)
}
