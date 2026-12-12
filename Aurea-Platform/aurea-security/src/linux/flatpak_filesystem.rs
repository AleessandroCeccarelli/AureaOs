// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Flatpak deployment filesystem hardening
// Copyright (C) 2026 Alessandro Ceccarelli

//! Descriptor-relative access to trusted system Flatpak deployment metadata.
//!
//! This module intentionally does not resolve Flatpak's `active` symlink or
//! enumerate OSTree refs. Those operations must be performed by the libostree
//! adapter, which must hand this module an already-open deployment directory
//! descriptor obtained from a verified deployment checkout. No pathname from
//! an IPC client is accepted.

use std::{
    fs::File,
    io::{self, Read},
    os::fd::{AsFd, OwnedFd},
    path::Path,
};

use nix::{
    fcntl::{openat, OFlag},
    sys::stat::{fstat, SFlag},
};

use super::flatpak_deployment::{FlatpakApplicationMetadata, parse_flatpak_application_metadata};

const MAX_METADATA_BYTES: usize = 64 * 1024;
const MAX_DEPLOYMENT_FILES: u64 = 1_000_000;

fn permission_denied(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, message)
}

fn verify_trusted_directory<Fd: AsFd>(fd: Fd) -> io::Result<()> {
    let stat = fstat(fd).map_err(io::Error::other)?;
    let kind = SFlag::from_bits_truncate(stat.st_mode);
    if !kind.contains(SFlag::S_IFDIR)
        || stat.st_uid != 0
        || stat.st_mode & 0o022 != 0
    {
        return Err(permission_denied(
            "Flatpak deployment directory is not a trusted root-owned directory",
        ));
    }
    Ok(())
}

/// Reads the deployed `metadata` file from an already-open, OSTree-verified
/// system deployment directory.
///
/// The caller must obtain `deployment_dir` from the trusted libostree
/// deployment resolver, not by following Flatpak's mutable `active` symlink
/// with std::fs. This function opens only the fixed leaf name using
/// openat(O_NOFOLLOW), verifies the inode type/owner/mode/size through fstat,
/// and reads through the descriptor to avoid pathname replacement races.
pub fn read_system_flatpak_deployment_metadata(
    deployment_dir: &OwnedFd,
) -> io::Result<FlatpakApplicationMetadata> {
    verify_trusted_directory(deployment_dir)?;

    let metadata_fd = openat(
        deployment_dir,
        "metadata",
        OFlag::O_RDONLY | OFlag::O_CLOEXEC | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK,
        nix::sys::stat::Mode::empty(),
    )
    .map_err(io::Error::other)?;

    let stat = fstat(&metadata_fd).map_err(io::Error::other)?;
    let kind = SFlag::from_bits_truncate(stat.st_mode);
    if !kind.contains(SFlag::S_IFREG)
        || stat.st_uid != 0
        || stat.st_mode & 0o022 != 0
        || stat.st_size <= 0
        || stat.st_size as u64 > MAX_METADATA_BYTES as u64
        || stat.st_nlink != 1
    {
        return Err(permission_denied(
            "Flatpak metadata is not a bounded, root-owned regular file",
        ));
    }

    let mut file = File::from(metadata_fd);
    let mut contents = Vec::with_capacity(stat.st_size as usize);
    file.take(MAX_METADATA_BYTES as u64 + 1)
        .read_to_end(&mut contents)?;
    if contents.is_empty() || contents.len() > MAX_METADATA_BYTES {
        return Err(permission_denied("Flatpak metadata size is invalid"));
    }
    let contents = std::str::from_utf8(&contents)
        .map_err(|_| permission_denied("Flatpak metadata is not valid UTF-8"))?;
    parse_flatpak_application_metadata(contents)
        .ok_or_else(|| permission_denied("Flatpak metadata failed strict parsing"))
}

/// Validates an OSTree deployment directory descriptor before it is handed
/// to the metadata reader. This does not authenticate the commit; signature
/// verification remains the responsibility of the libostree adapter.
pub fn validate_system_flatpak_deployment_directory<Fd: AsFd>(fd: Fd) -> io::Result<()> {
    verify_trusted_directory(fd)
}
