// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the active AureaOS seat session and its device registrations.

use std::{os::fd::OwnedFd, path::Path};

use aurea_session::{AureaSession, SessionDevice, SessionError, SessionEvent, SessionResult};

/// Coordinates seat activation and device access for compositor services.
///
/// This manager is the only compositor-layer owner allowed to open or close
/// session devices. DRM, input and other consumers receive session-owned
/// descriptors through this boundary and must release them before closure.
pub struct SessionManager {
    session: AureaSession,
}

impl SessionManager {
    /// Opens the system-selected seat backend and initializes its state.
    pub fn open() -> SessionResult<Self> {
        Ok(Self {
            session: AureaSession::open()?,
        })
    }

    /// Returns the active seat name.
    pub fn seat_name(&self) -> &str {
        self.session.seat_name()
    }

    /// Returns whether the seat currently permits device access.
    pub fn is_active(&self) -> bool {
        self.session.is_active()
    }

    /// Dispatches pending seat events and returns normalized transitions.
    pub fn dispatch(&mut self) -> SessionResult<Vec<SessionEvent>> {
        self.session.dispatch()
    }

    /// Opens a device through the active seat.
    pub fn open_device(&mut self, path: impl AsRef<Path>) -> SessionResult<SessionDevice> {
        self.session.open_device(path)
    }

    /// Closes the session registration after its consumers release resources.
    pub fn close_device(&mut self, device: SessionDevice) -> SessionResult<()> {
        self.session.close_device(device)
    }

    /// Closes all session registrations during ordered compositor shutdown.
    pub fn close_all_devices(&mut self) -> SessionResult<()> {
        self.session.close_all_devices()
    }

    /// Requests a virtual-terminal switch through the active seat.
    pub fn switch_session(&mut self, vt: i32) -> SessionResult<()> {
        self.session.switch_session(vt)
    }

    /// Returns an owned duplicate of the seat event descriptor.
    ///
    /// The caller must register the descriptor with its event loop and call
    /// dispatch when it becomes readable.
    pub fn duplicate_event_fd(&mut self) -> SessionResult<OwnedFd> {
        self.session
            .event_fd()?
            .try_clone_to_owned()
            .map_err(|error| SessionError::new("Unable to duplicate seat event descriptor", error))
    }
}
