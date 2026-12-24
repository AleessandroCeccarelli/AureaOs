// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared access to the single AureaOS seat session used by DRM and libinput.

use std::{
    cell::RefCell,
    collections::HashMap,
    os::fd::{AsRawFd, OwnedFd},
    path::Path,
    rc::Rc,
};

use aurea_session::{AureaSession, SessionDevice};

use super::{LinuxInputSession, session::LinuxInputError};

/// libinput adapter retaining each session registration until libinput closes it.
///
/// The Rc/RefCell is intentionally local to the compositor event-loop thread:
/// the underlying seat session is not a cross-thread resource.
pub struct AureaSessionInputAccess {
    session: Rc<RefCell<AureaSession>>,
    registrations: HashMap<i32, SessionDevice>,
}

impl AureaSessionInputAccess {
    pub fn new(session: Rc<RefCell<AureaSession>>) -> Self {
        Self { session, registrations: HashMap::new() }
    }
}

impl LinuxInputSession for AureaSessionInputAccess {
    fn open_device(&mut self, path: &Path, _flags: i32) -> Result<OwnedFd, i32> {
        let registration = self.session.try_borrow_mut()
            .map_err(|_| libc::EBUSY)?
            .open_device(path)
            .map_err(|_| libc::EIO)?;
        let descriptor = match registration.try_clone_fd() {
            Ok(fd) => fd,
            Err(error) => {
                let code = error.raw_os_error().unwrap_or(libc::EIO);
                if let Ok(mut session) = self.session.try_borrow_mut() {
                    let _ = session.close_device(registration);
                }
                return Err(code);
            }
        };
        let key = descriptor.as_raw_fd();
        if self.registrations.insert(key, registration).is_some() {
            return Err(libc::EIO);
        }
        Ok(descriptor)
    }

    fn close_device(&mut self, fd: OwnedFd) {
        let key = fd.as_raw_fd();
        drop(fd);
        let Some(registration) = self.registrations.remove(&key) else {
            tracing::error!(fd = key, "libinput closed a descriptor without an AureaOS session registration");
            return;
        };
        match self.session.try_borrow_mut() {
            Ok(mut session) => {
                if let Err(error) = session.close_device(registration) {
                    tracing::error!(%error, "AureaOS could not close a libinput session device");
                }
            }
            Err(_) => tracing::error!(fd = key, "AureaOS session was mutably borrowed while libinput closed a device"),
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
