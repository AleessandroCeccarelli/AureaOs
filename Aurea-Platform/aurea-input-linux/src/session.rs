// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! libinput context creation and session-mediated device access.

use std::{
    error::Error,
    fmt,
    os::fd::OwnedFd,
    path::Path,
};

use input::{Libinput, LibinputInterface};

/// Device access supplied by the active AureaOS seat session.
///
/// Implementations must route both operations through the same session
/// authority. In particular, closing a device must return its descriptor to
/// the session manager rather than merely dropping it.
pub trait LinuxInputSession {
    /// Opens a device using the access flags requested by libinput.
    ///
    /// The returned descriptor is owned by libinput until
    /// LinuxInputSession::close_device is called.
    fn open_device(&mut self, path: &Path, flags: i32) -> Result<OwnedFd, i32>;

    /// Closes a descriptor previously returned by open_device.
    fn close_device(&mut self, fd: OwnedFd);
}

struct SessionInterface<S> {
    session: S,
}

impl<S: LinuxInputSession + 'static> LibinputInterface for SessionInterface<S> {
    fn open_restricted(&mut self, path: &Path, flags: i32) -> Result<OwnedFd, i32> {
        self.session.open_device(path, flags)
    }

    fn close_restricted(&mut self, fd: OwnedFd) {
        self.session.close_device(fd);
    }
}

/// Errors produced while creating the native libinput context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxInputError {
    /// libinput rejected assignment to the requested seat.
    SeatAssignment,
}

impl fmt::Display for LinuxInputError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SeatAssignment => formatter.write_str("libinput rejected the active seat"),
        }
    }
}

impl Error for LinuxInputError {}

/// Creates an AureaOS-owned libinput context for the active seat.
///
/// The session implementation is retained by libinput and mediates every
/// device open/close operation. This function does not register an event
/// source: event-loop integration and AureaOS event conversion are separate
/// migration steps.
pub fn create_context<S: LinuxInputSession + 'static>(
    session: S,
    seat: &str,
) -> Result<Libinput, LinuxInputError> {
    let mut context = Libinput::new_with_udev(SessionInterface { session });
    context
        .udev_assign_seat(seat)
        .map_err(|_| LinuxInputError::SeatAssignment)?;
    Ok(context)
}
