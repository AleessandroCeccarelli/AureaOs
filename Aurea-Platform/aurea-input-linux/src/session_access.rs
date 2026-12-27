// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared access to the single AureaOS seat session used by DRM and libinput.

use std::{
    cell::RefCell,
    collections::{HashMap, hash_map::Entry},
    os::fd::{AsRawFd, OwnedFd},
    path::Path,
    rc::Rc,
};

use aurea_session::{AureaSession, SessionDevice, SessionDeviceAccess};

use super::{LinuxInputSession, session::LinuxInputError};

/// libinput adapter retaining each session registration until libinput closes it.
///
/// The Rc/RefCell is intentionally local to the compositor event-loop thread:
/// the underlying seat session is not a cross-thread resource. If a close
/// callback cannot borrow the session, its token is retained separately from
/// the recyclable raw-FD lookup until a later owner-thread opportunity.
pub struct AureaSessionInputAccess {
    session: Rc<RefCell<AureaSession>>,
    registrations: HashMap<i32, SessionDevice>,
    pending_closes: Vec<SessionDevice>,
}

impl AureaSessionInputAccess {
    pub fn new(session: Rc<RefCell<AureaSession>>) -> Self {
        Self {
            session,
            registrations: HashMap::new(),
            pending_closes: Vec::new(),
        }
    }

    /// Completes close callbacks deferred because AureaSession was borrowed.
    ///
    /// This is called before admitting another device open. It must run on the
    /// session owner thread and outside any existing mutable session borrow.
    fn flush_pending_closes(&mut self) -> Result<(), i32> {
        if self.pending_closes.is_empty() {
            return Ok(());
        }

        let mut session = self.session.try_borrow_mut().map_err(|_| libc::EBUSY)?;
        let pending = std::mem::take(&mut self.pending_closes);
        let mut first_error = None;

        for registration in pending {
            if let Err(error) = session.close_device(registration) {
                tracing::error!(%error, "AureaOS could not complete a deferred libinput device close");
                first_error.get_or_insert(libc::EIO);
            }
        }

        match first_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

impl LinuxInputSession for AureaSessionInputAccess {
    fn open_device(&mut self, path: &Path, flags: i32) -> Result<OwnedFd, i32> {
        // Translate libinput's raw request at the provider boundary. Aurea Session
        // receives a typed access requirement, never an opaque flag mask.
        if flags & libc::O_ACCMODE != libc::O_RDWR
            || flags & libc::O_NONBLOCK == 0
            || flags & libc::O_CLOEXEC == 0
        {
            tracing::error!(requested_flags = flags, "libinput requested unsupported device access flags");
            return Err(libc::EINVAL);
        }
        // Never admit a new registration while an earlier close callback is
        // still waiting for the session owner to process it.
        self.flush_pending_closes()?;

        let registration = self
            .session
            .try_borrow_mut()
            .map_err(|_| libc::EBUSY)?
            .open_device(path, SessionDeviceAccess::ReadWrite)
            .map_err(|_| libc::EIO)?;

        let descriptor = match registration.try_clone_fd() {
            Ok(fd) => fd,
            Err(error) => {
                let code = error.raw_os_error().unwrap_or(libc::EIO);
                match self.session.try_borrow_mut() {
                    Ok(mut session) => {
                        if let Err(close_error) = session.close_device(registration) {
                            tracing::error!(%close_error, "AureaOS failed to roll back an Input descriptor duplication");
                        }
                    }
                    Err(_) => {
                        // Keep the registration token: dropping it here would
                        // sever the adapter's only return path.
                        self.pending_closes.push(registration);
                    }
                }
                return Err(code);
            }
        };

        let key = descriptor.as_raw_fd();
        match self.registrations.entry(key) {
            Entry::Vacant(entry) => {
                entry.insert(registration);
                Ok(descriptor)
            }
            Entry::Occupied(_) => {
                // A raw FD collision must never replace the older token.
                drop(descriptor);
                match self.session.try_borrow_mut() {
                    Ok(mut session) => {
                        if let Err(error) = session.close_device(registration) {
                            tracing::error!(%error, "AureaOS failed to close a registration after an FD-key collision");
                        }
                    }
                    Err(_) => self.pending_closes.push(registration),
                }
                Err(libc::EIO)
            }
        }
    }

    fn finish_close(&mut self) -> Result<(), i32> {
        self.flush_pending_closes()?;
        if !self.registrations.is_empty() {
            tracing::error!(
                remaining = self.registrations.len(),
                "libinput context teardown left Input session registrations without close callbacks",
            );
            return Err(libc::EIO);
        }
        Ok(())
    }

    fn close_device(&mut self, fd: OwnedFd) {
        let key = fd.as_raw_fd();
        drop(fd);

        let Some(registration) = self.registrations.remove(&key) else {
            tracing::error!(
                fd = key,
                "libinput closed a descriptor without an AureaOS session registration"
            );
            return;
        };

        match self.session.try_borrow_mut() {
            Ok(mut session) => {
                if let Err(error) = session.close_device(registration) {
                    tracing::error!(%error, "AureaOS could not close a libinput session device");
                }
            }
            Err(_) => {
                // The raw FD is already closed and may be reused. Do not put
                // this token back in the FD-keyed map.
                self.pending_closes.push(registration);
                tracing::warn!(
                    pending = self.pending_closes.len(),
                    "AureaOS deferred a libinput close until the session owner is available",
                );
            }
        }
    }
}

impl Drop for AureaSessionInputAccess {
    fn drop(&mut self) {
        if !self.pending_closes.is_empty() {
            tracing::error!(
                pending = self.pending_closes.len(),
                "Input adapter dropped with deferred session registrations; AureaSession must close its remaining registrations during owner-thread cleanup",
            );
        }
    }
}

/// Creates a libinput context backed by the already-open AureaOS seat session.
pub fn create_context_from_session(
    session: Rc<RefCell<AureaSession>>,
    seat: &str,
) -> Result<input::Libinput, LinuxInputError> {
    super::session::create_context(AureaSessionInputAccess::new(session), seat)
}
