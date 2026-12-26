// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! libinput context creation and session-mediated device access.

use std::{cell::RefCell, error::Error, fmt, os::fd::OwnedFd, path::Path, rc::Rc};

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

    /// Completes adapter-owned deferred closes after the libinput context has
    /// been destroyed and all its close callbacks have run.
    fn finish_close(&mut self) -> Result<(), i32> {
        Ok(())
    }
}

type SharedSession = Rc<RefCell<Box<dyn LinuxInputSession>>>;

struct SessionInterface {
    session: SharedSession,
}

impl LibinputInterface for SessionInterface {
    fn open_restricted(&mut self, path: &Path, flags: i32) -> Result<OwnedFd, i32> {
        self.session
            .try_borrow_mut()
            .map_err(|_| libc::EBUSY)?
            .open_device(path, flags)
    }

    fn close_restricted(&mut self, fd: OwnedFd) {
        match self.session.try_borrow_mut() {
            Ok(mut session) => session.close_device(fd),
            Err(_) => {
                // A reentrant close cannot safely invoke the adapter. Keep
                // the descriptor alive only until this callback returns;
                // concrete adapters must avoid this path by owner-thread
                // teardown ordering.
                drop(fd);
                tracing::error!(
                    "libinput close callback re-entered a borrowed AureaOS Input session adapter"
                );
            }
        }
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

/// Shared adapter state retained by LinuxInputBackend through context teardown.
pub(crate) struct LinuxInputSessionHandle {
    session: SharedSession,
}

impl LinuxInputSessionHandle {
    pub(crate) fn new<S: LinuxInputSession + 'static>(session: S) -> Self {
        Self {
            session: Rc::new(RefCell::new(Box::new(session))),
        }
    }

    pub(crate) fn finish_close(&self) -> Result<(), i32> {
        self.session
            .try_borrow_mut()
            .map_err(|_| libc::EBUSY)?
            .finish_close()
    }

    fn interface(&self) -> SessionInterface {
        SessionInterface {
            session: Rc::clone(&self.session),
        }
    }
}

/// Creates a libinput context for an existing shared session adapter.
pub(crate) fn create_context_from_handle(
    handle: &LinuxInputSessionHandle,
    seat: &str,
) -> Result<Libinput, LinuxInputError> {
    let mut context = Libinput::new_with_udev(handle.interface());
    context
        .udev_assign_seat(seat)
        .map_err(|_| LinuxInputError::SeatAssignment)?;
    Ok(context)
}

/// Creates an AureaOS-owned libinput context for the active seat.
///
/// This standalone constructor leaves lifecycle ownership with the caller.
/// Desktop composition should prefer LinuxInputBackend, which retains the
/// adapter handle and exposes an explicit post-context teardown result.
pub fn create_context<S: LinuxInputSession + 'static>(
    session: S,
    seat: &str,
) -> Result<Libinput, LinuxInputError> {
    let handle = LinuxInputSessionHandle::new(session);
    create_context_from_handle(&handle, seat)
}
