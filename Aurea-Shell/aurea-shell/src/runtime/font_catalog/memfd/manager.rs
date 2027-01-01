// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Creates immutable, bounded memfd objects for cross-process font transfer.

use std::{
    fs::File,
    io::Write,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
};

const MAX_FONT_MEMFD_BYTES: usize = 64 * 1024 * 1024;
const REQUIRED_SEALS: libc::c_int =
    libc::F_SEAL_WRITE | libc::F_SEAL_GROW | libc::F_SEAL_SHRINK | libc::F_SEAL_SEAL;

/// A font payload backed by a read-only-after-sealing memory file.
///
/// The descriptor is owned and closed with this value. Callers must clone the
/// descriptor for each D-Bus transfer and must not cache unbounded instances.
#[derive(Debug)]
pub(crate) struct SealedFontMemfd {
    descriptor: OwnedFd,
    byte_length: u64,
}

impl SealedFontMemfd {
    pub(crate) fn try_clone_descriptor(&self) -> std::io::Result<OwnedFd> {
        self.descriptor.try_clone()
    }

    pub(crate) fn byte_length(&self) -> u64 {
        self.byte_length
    }
}

/// Copies already-validated in-memory font bytes into a sealed memfd.
///
/// This function performs allocation and writes; it must only be called by a
/// bounded background preparation worker, never from a D-Bus method handler,
/// render callback or compositor event loop.
pub(crate) fn create_sealed_font_memfd(bytes: &[u8]) -> std::io::Result<SealedFontMemfd> {
    if bytes.is_empty() || bytes.len() > MAX_FONT_MEMFD_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "font payload is outside the memfd size limit",
        ));
    }

    let name = c"aurea-font-face";
    // SAFETY: name is a static NUL-terminated string and flags are valid Linux
    // memfd flags. The returned descriptor is immediately adopted by OwnedFd.
    let raw = unsafe {
        libc::memfd_create(
            name.as_ptr(),
            libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING,
        )
    };
    if raw < 0 {
        return Err(std::io::Error::last_os_error());
    }

    // SAFETY: memfd_create returned a new descriptor exclusively owned here.
    let descriptor = unsafe { OwnedFd::from_raw_fd(raw) };
    let mut file = File::from(descriptor);
    file.write_all(bytes)?;

    // SAFETY: fcntl operates on our live memfd descriptor. All writes have
    // completed, and the complete seal set prevents later mutation or resizing.
    let result = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_ADD_SEALS, REQUIRED_SEALS) };
    if result < 0 {
        return Err(std::io::Error::last_os_error());
    }

    // SAFETY: F_GET_SEALS reads the seal mask from the same live descriptor.
    let seals = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GET_SEALS) };
    if seals < 0 {
        return Err(std::io::Error::last_os_error());
    }
    if seals & REQUIRED_SEALS != REQUIRED_SEALS {
        return Err(std::io::Error::other("font memfd did not retain all required seals"));
    }

    let descriptor: OwnedFd = file.into();
    Ok(SealedFontMemfd {
        descriptor,
        byte_length: bytes.len() as u64,
    })
}

#[cfg(test)]
#[path = "../../tests/unit/font_catalog/memfd_tests.rs"]
mod tests;
