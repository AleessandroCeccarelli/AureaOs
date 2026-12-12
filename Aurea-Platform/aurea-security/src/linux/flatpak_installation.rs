// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — system Flatpak installation traversal
// Copyright (C) 2026 Alessandro Ceccarelli

//! Descriptor-relative traversal of the system Flatpak installation tree.
//!
//! This module deliberately opens only the system installation. Every path
//! component is fixed by validated metadata and opened with O_NOFOLLOW;
//! directory ownership and write permissions are checked through fstat.
//! User installations and dynamic enumeration are separate integration work.

use std::{
    io,
    os::fd::OwnedFd,
};

use nix::{
    fcntl::{OFlag, openat},
    sys::stat::{Mode, SFlag, fstat},
};

const APP_DIRECTORY: &str = "app";

/// Descriptor-anchored root of the system Flatpak application tree.
pub struct SystemFlatpakInstallation {
    root: OwnedFd,
    applications: OwnedFd,
}

/// Descriptor-anchored app/architecture/branch directory.
pub struct SystemFlatpakBranchDirectory {
    directory: OwnedFd,
}

impl SystemFlatpakBranchDirectory {
    /// Borrow the already-open branch directory for the active-deployment
    /// resolver. The descriptor must not be replaced with a pathname lookup.
    pub fn as_fd(&self) -> &OwnedFd {
        &self.directory
    }
}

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
            "system Flatpak directory is not root-owned and non-writable",
        ));
    }
    Ok(())
}

fn valid_component(value: &str, max_bytes: usize) -> bool {
    !value.is_empty()
        && value.len() <= max_bytes
        && value != "."
        && value != ".."
        && value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
        })
}

/// Opens /var/lib/flatpak/app without following a symlink at any level.
pub fn open_system_flatpak_installation() -> io::Result<SystemFlatpakInstallation> {
    let filesystem_root = openat(
        nix::libc::AT_FDCWD,
        "/",
        OFlag::O_PATH | OFlag::O_CLOEXEC | OFlag::O_DIRECTORY,
        Mode::empty(),
    )
    .map_err(io::Error::other)?;
    let var_directory = openat(
        &filesystem_root,
        "var",
        OFlag::O_RDONLY | OFlag::O_CLOEXEC | OFlag::O_NOFOLLOW | OFlag::O_DIRECTORY,
        Mode::empty(),
    )
    .map_err(io::Error::other)?;
    verify_directory(&var_directory)?;
    let lib_directory = openat(
        &var_directory,
        "lib",
        OFlag::O_RDONLY | OFlag::O_CLOEXEC | OFlag::O_NOFOLLOW | OFlag::O_DIRECTORY,
        Mode::empty(),
    )
    .map_err(io::Error::other)?;
    verify_directory(&lib_directory)?;
    let root = openat(
        &lib_directory,
        "flatpak",
        OFlag::O_RDONLY | OFlag::O_CLOEXEC | OFlag::O_NOFOLLOW | OFlag::O_DIRECTORY,
        Mode::empty(),
    )
    .map_err(io::Error::other)?;
    verify_directory(&root)?;

    let applications = openat(
        &root,
        APP_DIRECTORY,
        OFlag::O_RDONLY
            | OFlag::O_CLOEXEC
            | OFlag::O_NOFOLLOW
            | OFlag::O_DIRECTORY
            | OFlag::O_NONBLOCK,
        Mode::empty(),
    )
    .map_err(io::Error::other)?;
    verify_directory(&applications)?;

    Ok(SystemFlatpakInstallation { root, applications })
}

impl SystemFlatpakInstallation {
    /// Opens one app/architecture/branch chain relative to the pinned
    /// installation descriptor. Identifiers are validated as single path
    /// components; symlinks, writable directories and non-directories fail.
    pub fn open_branch(
        &self,
        application_id: &str,
        architecture: &str,
        branch: &str,
    ) -> io::Result<SystemFlatpakBranchDirectory> {
        if !valid_application_id(application_id)
            || !valid_component(architecture, 64)
            || !valid_component(branch, 255)
        {
            return Err(denied("system Flatpak reference is invalid"));
        }

        // Revalidate the anchors before each traversal. The open descriptors
        // pin the directory objects even if an administrator updates links.
        verify_directory(&self.root)?;
        verify_directory(&self.applications)?;

        let application = openat(
            &self.applications,
            application_id,
            OFlag::O_RDONLY
                | OFlag::O_CLOEXEC
                | OFlag::O_NOFOLLOW
                | OFlag::O_DIRECTORY
                | OFlag::O_NONBLOCK,
            Mode::empty(),
        )
        .map_err(io::Error::other)?;
        verify_directory(&application)?;

        let architecture_directory = openat(
            &application,
            architecture,
            OFlag::O_RDONLY
                | OFlag::O_CLOEXEC
                | OFlag::O_NOFOLLOW
                | OFlag::O_DIRECTORY
                | OFlag::O_NONBLOCK,
            Mode::empty(),
        )
        .map_err(io::Error::other)?;
        verify_directory(&architecture_directory)?;

        let branch_directory = openat(
            &architecture_directory,
            branch,
            OFlag::O_RDONLY
                | OFlag::O_CLOEXEC
                | OFlag::O_NOFOLLOW
                | OFlag::O_DIRECTORY
                | OFlag::O_NONBLOCK,
            Mode::empty(),
        )
        .map_err(io::Error::other)?;
        verify_directory(&branch_directory)?;

        Ok(SystemFlatpakBranchDirectory {
            directory: branch_directory,
        })
    }
}

fn valid_application_id(value: &str) -> bool {
    if value.len() > 255 || value.is_empty() || !value.contains('.') {
        return false;
    }
    value.split('.').all(|component| {
        !component.is_empty()
            && component.len() <= 63
            && component
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    })
}
