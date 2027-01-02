// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield runtime directory
// Copyright (C) 2027 Alessandro Ceccarelli

//! Creates the per-session private directory used by Shield's Unix socket.

use std::{
    fs,
    io,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
};

/// Owns the private directory containing the Shield IPC socket.
#[derive(Debug, Clone)]
pub(super) struct ShieldRuntimeDirectory {
    path: PathBuf,
}

impl ShieldRuntimeDirectory {
    /// Validates the session runtime root and creates a private Shield child.
    ///
    /// The socket server applies mode 0660 to the socket itself. Its parent
    /// remains mode 0700, so no other local account can traverse to it.
    pub(super) fn open() -> io::Result<Self> {
        let runtime_root = std::env::var_os("XDG_RUNTIME_DIR")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::new(
                io::ErrorKind::NotFound,
                "XDG_RUNTIME_DIR is required for Shield IPC",
            ))?;

        validate_private_directory(&runtime_root)?;
        let path = runtime_root.join("aureaos");
        match fs::create_dir(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        validate_private_directory(&path)?;
        Ok(Self { path })
    }

    pub(super) fn socket_path(&self) -> PathBuf {
        self.path.join("shield.sock")
    }

    #[allow(dead_code)]
    pub(super) fn path(&self) -> &Path {
        &self.path
    }
}

fn validate_private_directory(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir()
        || metadata.file_type().is_symlink()
        || metadata.uid() != unsafe { libc::geteuid() }
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Shield runtime directory is not an owned directory",
        ));
    }

    // Tighten an owned directory before use, then verify the resulting mode.
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir()
        || metadata.file_type().is_symlink()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o077 != 0
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Shield runtime directory permissions are not private",
        ));
    }
    Ok(())
}
