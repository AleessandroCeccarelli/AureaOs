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
};

use nix::{
    fcntl::{openat, OFlag},
    sys::stat::{fstat, SFlag},
};

use super::flatpak_deployment::{FlatpakApplicationMetadata, parse_flatpak_application_metadata};

const MAX_METADATA_BYTES: usize = 64 * 1024;

/// A pinned, root-owned system Flatpak deployment snapshot.
///
/// The private descriptors keep the deployment and its `files` tree anchored
/// to the same opened directory object. The value is not Clone and cannot be
/// reconstructed from untrusted path strings.
pub struct SystemFlatpakDeployment {
    deployment_directory: OwnedFd,
    files_directory: OwnedFd,
    metadata: FlatpakApplicationMetadata,
}

impl SystemFlatpakDeployment {
    pub fn metadata(&self) -> &FlatpakApplicationMetadata {
        &self.metadata
    }

    pub fn deployment_directory(&self) -> &OwnedFd {
        &self.deployment_directory
    }

    pub fn files_directory(&self) -> &OwnedFd {
        &self.files_directory
    }
}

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

fn verify_metadata_file(stat: &nix::libc::stat) -> io::Result<()> {
    let kind = SFlag::from_bits_truncate(stat.st_mode as _);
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
    Ok(())
}

fn same_metadata_snapshot(before: &nix::libc::stat, after: &nix::libc::stat) -> bool {
    before.st_dev == after.st_dev
        && before.st_ino == after.st_ino
        && before.st_uid == after.st_uid
        && before.st_gid == after.st_gid
        && before.st_mode == after.st_mode
        && before.st_nlink == after.st_nlink
        && before.st_size == after.st_size
        && before.st_mtime == after.st_mtime
        && before.st_ctime == after.st_ctime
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

    let stat_before = fstat(&metadata_fd).map_err(io::Error::other)?;
    verify_metadata_file(&stat_before)?;

    let mut file = File::from(metadata_fd);
    let mut contents = Vec::with_capacity(stat_before.st_size as usize);
    file.by_ref()
        .take(MAX_METADATA_BYTES as u64 + 1)
        .read_to_end(&mut contents)?;
    if contents.is_empty() || contents.len() > MAX_METADATA_BYTES {
        return Err(permission_denied("Flatpak metadata size is invalid"));
    }

    // Re-check the opened inode after the bounded read. A concurrent in-place
    // mutation must not turn a previously checked metadata snapshot into an
    // accepted identity record.
    let stat_after = fstat(&file).map_err(io::Error::other)?;
    verify_metadata_file(&stat_after)?;
    if !same_metadata_snapshot(&stat_before, &stat_after) {
        return Err(permission_denied(
            "Flatpak metadata changed while it was being read",
        ));
    }
    let contents = std::str::from_utf8(&contents)
        .map_err(|_| permission_denied("Flatpak metadata is not valid UTF-8"))?;
    parse_flatpak_application_metadata(contents)
        .ok_or_else(|| permission_denied("Flatpak metadata failed strict parsing"))
}

/// Builds a pinned system deployment snapshot from a directory descriptor
/// supplied by the trusted libostree deployment resolver.
pub fn pin_system_flatpak_deployment(
    deployment_directory: OwnedFd,
) -> io::Result<SystemFlatpakDeployment> {
    validate_system_flatpak_deployment_directory(&deployment_directory)?;
    let metadata = read_system_flatpak_deployment_metadata(&deployment_directory)?;
    let files_directory = open_system_flatpak_files_directory(&deployment_directory)?;
    Ok(SystemFlatpakDeployment {
        deployment_directory,
        files_directory,
        metadata,
    })
}

/// Opens the fixed `files` directory relative to the already-open
/// deployment descriptor. The child must be a real directory, not a symlink,
/// and must satisfy the same root ownership and mode policy.
pub fn open_system_flatpak_files_directory(
    deployment_dir: &OwnedFd,
) -> io::Result<OwnedFd> {
    verify_trusted_directory(deployment_dir)?;
    let files_fd = openat(
        deployment_dir,
        "files",
        OFlag::O_RDONLY
            | OFlag::O_CLOEXEC
            | OFlag::O_NOFOLLOW
            | OFlag::O_DIRECTORY
            | OFlag::O_NONBLOCK,
        nix::sys::stat::Mode::empty(),
    )
    .map_err(io::Error::other)?;
    verify_trusted_directory(&files_fd)?;
    Ok(files_fd)
}

/// Validates an OSTree deployment directory descriptor before it is handed
/// to the metadata reader. This does not authenticate the commit; signature
/// verification remains the responsibility of the libostree adapter.
pub fn validate_system_flatpak_deployment_directory<Fd: AsFd>(fd: Fd) -> io::Result<()> {
    verify_trusted_directory(fd)
}
