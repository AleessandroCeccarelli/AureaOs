// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — trusted Flatpak origin policy loading
// Copyright (C) 2026 Alessandro Ceccarelli

//! Loads the system Flatpak trust policy from a descriptor-anchored,
//! root-managed configuration file. Parsing alone never establishes trust.

use std::{
    fs::File,
    io::{self, Read},
    os::fd::OwnedFd,
};

use nix::{
    fcntl::{OFlag, openat},
    sys::stat::{Mode, SFlag, fstat},
};

use super::flatpak_deployment::{FlatpakOriginPolicy, parse_flatpak_origin_policy};

const POLICY_DIRECTORY: &str = "aureaos";
const POLICY_FILE: &str = "flatpak-origin.conf";
const MAX_POLICY_BYTES: u64 = 32 * 1024;

fn denied(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, message)
}

fn verify_directory(fd: &OwnedFd) -> io::Result<()> {
    let stat = fstat(fd).map_err(io::Error::other)?;
    if !SFlag::from_bits_truncate(stat.st_mode).contains(SFlag::S_IFDIR)
        || stat.st_uid != 0
        || stat.st_mode & 0o022 != 0
    {
        return Err(denied(
            "Flatpak policy directory is not root-owned and protected",
        ));
    }
    Ok(())
}

fn verify_policy_file(stat: &nix::libc::stat) -> io::Result<()> {
    if !SFlag::from_bits_truncate(stat.st_mode as _).contains(SFlag::S_IFREG)
        || stat.st_uid != 0
        || stat.st_mode & 0o022 != 0
        || stat.st_size <= 0
        || stat.st_size as u64 > MAX_POLICY_BYTES
        || stat.st_nlink != 1
    {
        return Err(denied(
            "Flatpak policy is not a bounded, protected regular file",
        ));
    }
    Ok(())
}

fn same_snapshot(before: &nix::libc::stat, after: &nix::libc::stat) -> bool {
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

/// Opens /etc/aureaos/flatpak-origin.conf without following symlinks and
/// accepts it only when every directory and the file itself are root-owned
/// and not writable by group or others. The opened inode is checked again
/// after the bounded read to reject in-place replacement or mutation.
pub fn load_system_flatpak_origin_policy() -> io::Result<FlatpakOriginPolicy> {
    let filesystem_root = File::open("/")?;
    let etc_directory = openat(
        &filesystem_root,
        "etc",
        OFlag::O_RDONLY | OFlag::O_CLOEXEC | OFlag::O_NOFOLLOW | OFlag::O_DIRECTORY,
        Mode::empty(),
    )
    .map_err(io::Error::other)?;
    verify_directory(&etc_directory)?;

    let policy_directory = openat(
        &etc_directory,
        POLICY_DIRECTORY,
        OFlag::O_RDONLY | OFlag::O_CLOEXEC | OFlag::O_NOFOLLOW | OFlag::O_DIRECTORY,
        Mode::empty(),
    )
    .map_err(io::Error::other)?;
    verify_directory(&policy_directory)?;

    let policy_fd = openat(
        &policy_directory,
        POLICY_FILE,
        OFlag::O_RDONLY | OFlag::O_CLOEXEC | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK,
        Mode::empty(),
    )
    .map_err(io::Error::other)?;
    let before = fstat(&policy_fd).map_err(io::Error::other)?;
    verify_policy_file(&before)?;

    let mut file = File::from(policy_fd);
    let mut bytes = Vec::with_capacity(before.st_size as usize);
    file.by_ref()
        .take(MAX_POLICY_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_POLICY_BYTES {
        return Err(denied("Flatpak policy size is invalid"));
    }

    let after = fstat(&file).map_err(io::Error::other)?;
    verify_policy_file(&after)?;
    if !same_snapshot(&before, &after) {
        return Err(denied("Flatpak policy changed while being read"));
    }

    let text =
        std::str::from_utf8(&bytes).map_err(|_| denied("Flatpak policy is not valid UTF-8"))?;
    parse_flatpak_origin_policy(text).ok_or_else(|| denied("Flatpak policy failed strict parsing"))
}
