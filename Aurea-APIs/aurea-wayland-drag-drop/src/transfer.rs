// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Wayland drag-and-drop client adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Close-on-exec pipes for streaming data-device transfers.

use std::{
    fs::File,
    io,
    os::fd::{FromRawFd, OwnedFd},
};

pub(crate) fn pipe() -> io::Result<(File, OwnedFd)> {
    let mut descriptors = [-1; 2];
    // SAFETY: `descriptors` points to two writable integers, and both returned
    // descriptors are immediately adopted by exactly one owning Rust type.
    let result = unsafe { libc::pipe2(descriptors.as_mut_ptr(), libc::O_CLOEXEC) };
    if result < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: successful pipe2 returns two fresh owned descriptors.
    let reader = unsafe { File::from_raw_fd(descriptors[0]) };
    let writer = unsafe { OwnedFd::from_raw_fd(descriptors[1]) };
    Ok((reader, writer))
}
