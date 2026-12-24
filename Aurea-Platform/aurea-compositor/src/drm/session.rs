// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS seat-session ownership for the DRM and input domains.

use std::{cell::RefCell, error::Error, fmt, rc::Rc};

use aurea_session::AureaSession;
use aurea_input_linux::{LinuxInputBackend, LinuxInputError, create_context_from_session};

/// Error returned while initializing or managing the AureaOS session.
#[derive(Debug)]
pub struct DrmSessionError {
    message: String,
}

impl DrmSessionError {
    fn new(message: impl Into<String>) -> Self { Self { message: message.into() } }
}

impl fmt::Display for DrmSessionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}
impl Error for DrmSessionError {}

/// One AureaOS-owned seat session shared by DRM and libinput consumers.
#[derive(Clone)]
pub struct DrmSession {
    session: Rc<RefCell<AureaSession>>,
}

impl DrmSession {
    /// Opens the unique AureaOS seat session.
    pub fn new() -> Result<Self, DrmSessionError> {
        let session = AureaSession::open()
            .map_err(|error| DrmSessionError::new(error.to_string()))?;
        Ok(Self { session: Rc::new(RefCell::new(session)) })
    }

    pub fn is_active(&self) -> bool {
        self.session.try_borrow().is_ok_and(|session| session.is_active())
    }

    pub fn seat(&self) -> String {
        self.session.try_borrow()
            .map(|session| session.seat_name().to_owned())
            .unwrap_or_default()
    }

    /// Shares the exact session owner with libinput; no second libseat session is created.
    pub fn input_backend(&self) -> Result<LinuxInputBackend, LinuxInputError> {
        let seat = self.seat();
        create_context_from_session(Rc::clone(&self.session), &seat)
            .and_then(LinuxInputBackend::from_context)
    }

    /// Creates the session's Calloop readiness source.
    pub fn create_event_source(
        &self,
    ) -> Result<calloop::generic::Generic<std::os::fd::OwnedFd>, DrmSessionError> {
        self.session.try_borrow_mut()
            .map_err(|_| DrmSessionError::new("AureaOS session is already borrowed"))?
            .create_event_source()
            .map_err(|error| DrmSessionError::new(error.to_string()))
    }

    /// Dispatches platform events and returns AureaOS session transitions.
    pub fn dispatch(&self) -> Result<Vec<aurea_session::SessionEvent>, DrmSessionError> {
        self.session.try_borrow_mut()
            .map_err(|_| DrmSessionError::new("AureaOS session is already borrowed"))?
            .dispatch()
            .map_err(|error| DrmSessionError::new(error.to_string()))
    }

    pub fn with_session<T>(
        &self,
        operation: impl FnOnce(&mut AureaSession) -> Result<T, aurea_session::SessionError>,
    ) -> Result<T, DrmSessionError> {
        let mut session = self.session.try_borrow_mut()
            .map_err(|_| DrmSessionError::new("AureaOS session is already borrowed"))?;
        operation(&mut session).map_err(|error| DrmSessionError::new(error.to_string()))
    }

    pub fn shared(&self) -> Rc<RefCell<AureaSession>> {
        Rc::clone(&self.session)
    }
}
