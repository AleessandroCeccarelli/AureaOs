// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield runtime directory
// Copyright (C) 2027 Alessandro Ceccarelli

//! Creates the per-session private directory used by Shield's Unix socket.

use std::{
    ffi::CString,
    io,
    os::fd::{FromRawFd, OwnedFd},
    os::unix::ffi::OsStrExt,
    path::PathBuf,
};

/// Owns the private directory containing the Shield IPC socket.
#[derive(Debug, Clone)]
pub(super) struct ShieldRuntimeDirectory {
    path: PathBuf,
    // Keep both validated directory inodes pinned for the service lifetime.
    _runtime_root: OwnedFd,
    _directory: OwnedFd,
}

impl ShieldRuntimeDirectory {
    /// Opens the session runtime root without following a final symlink and
    /// creates/opens the Shield child relative to that pinned directory fd.
    pub(super) fn open() -> io::Result<Self> {
        let runtime_root = std::env::var_os("XDG_RUNTIME_DIR")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::new(
                io::ErrorKind::NotFound,
                "XDG_RUNTIME_DIR is required for Shield IPC",
            ))?;
        if !runtime_root.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "XDG_RUNTIME_DIR must be absolute",
            ));
        }

        let root_path = CString::new(runtime_root.as_os_str().as_bytes())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid runtime path"))?;
        // SAFETY: root_path is a valid NUL-terminated path. The returned
        // descriptor is owned by this function and immediately wrapped.
        let root_fd = unsafe {
            libc::open(
                root_path.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            )
        };
        if root_fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: open returned a new descriptor owned by this function.
        let root_fd = unsafe { OwnedFd::from_raw_fd(root_fd) };
        verify_directory_fd(&root_fd, true)?;

        let child_name = CString::new("aureaos").expect("static directory name");
        // SAFETY: root_fd is an open directory and child_name is NUL terminated.
        let mkdir_result = unsafe { libc::mkdirat(root_fd.as_raw_fd(), child_name.as_ptr(), 0o700) };
        if mkdir_result < 0 {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::AlreadyExists {
                return Err(error);
            }
        }

        // SAFETY: openat is relative to the pinned runtime directory and
        // O_NOFOLLOW prevents a symlink substitution for the child entry.
        let child_fd = unsafe {
            libc::openat(
                root_fd.as_raw_fd(),
                child_name.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            )
        };
        if child_fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: openat returned a new descriptor owned by this function.
        let child_fd = unsafe { OwnedFd::from_raw_fd(child_fd) };
        verify_directory_fd(&child_fd, false)?;

        Ok(Self {
            path: runtime_root.join("aureaos"),
            _runtime_root: root_fd,
            _directory: child_fd,
        })
    }

    pub(super) fn socket_path(&self) -> PathBuf {
        self.path.join("shield.sock")
    }
}

fn verify_directory_fd(fd: &OwnedFd, runtime_root: bool) -> io::Result<()> {
    let mut metadata = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: fd is valid and metadata points to writable storage for stat.
    if unsafe { libc::fstat(fd.as_raw_fd(), metadata.as_mut_ptr()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: fstat succeeded and initialized the complete stat structure.
    let metadata = unsafe { metadata.assume_init() };
    let effective_uid = unsafe { libc::geteuid() };
    if metadata.st_uid != effective_uid || metadata.st_mode & libc::S_IFMT != libc::S_IFDIR {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Shield runtime directory is not an owned directory",
        ));
    }

    if runtime_root && metadata.st_mode & 0o077 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "XDG_RUNTIME_DIR is accessible by other users",
        ));
    }

    if !runtime_root {
        // SAFETY: fd refers to the directory opened with O_DIRECTORY|O_NOFOLLOW.
        if unsafe { libc::fchmod(fd.as_raw_fd(), 0o700) } < 0 {
            return Err(io::Error::last_os_error());
        }
        // Verify the mode on the same pinned inode, not by re-resolving a path.
        let mut verified = std::mem::MaybeUninit::<libc::stat>::uninit();
        // SAFETY: fd remains valid and verified points to writable stat storage.
        if unsafe { libc::fstat(fd.as_raw_fd(), verified.as_mut_ptr()) } < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: fstat succeeded and initialized the complete stat structure.
        let verified = unsafe { verified.assume_init() };
        if verified.st_uid != effective_uid || verified.st_mode & 0o077 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Shield runtime directory permissions are not private",
            ));
        }
    }
    Ok(())
}

use std::os::fd::AsRawFd;
