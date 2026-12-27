// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the one Aurea Session instance attached to the compositor event loop.

use std::{
    cell::RefCell,
    io,
    rc::Rc,
};

use aurea_compositor::service::{
    CompositorSourceId,
    WaylandCompositorService,
};
use aurea_session::{AureaSession, SessionDevice, SessionDeviceAccess};
use std::path::Path;

use super::coordinator::dispatch::dispatch_session_events;

/// Composition-owned handle to the authoritative libseat session.
///
/// This value and its callback remain on the compositor worker thread.
/// The compositor runtime owns removal of the registered Calloop source;
/// its `run_until` contract removes every domain source before returning.
pub struct SessionOwner {
    session: Rc<RefCell<AureaSession>>,
    _source_id: CompositorSourceId,
}

impl SessionOwner {
    /// Opens one system seat and registers its readiness source on the
    /// compositor's existing Calloop loop.
    pub fn register(runtime: &mut WaylandCompositorService) -> io::Result<Self> {
        let mut session = AureaSession::open()
            .map_err(|error| io::Error::other(format!("unable to open Aurea Session: {error}")))?;
        let source = session
            .create_event_source()
            .map_err(|error| io::Error::other(format!("unable to create Aurea Session source: {error}")))?;
        let session = Rc::new(RefCell::new(session));
        let callback_session = Rc::clone(&session);

        let source_id = runtime
            .register_source(source, move |_, _, _| {
                dispatch_session_events(&callback_session)?;
                Ok(calloop::PostAction::Continue)
            })
            .map_err(|error| {
                io::Error::other(format!("unable to register Aurea Session source: {error}"))
            })?;

        Ok(Self {
            session,
            _source_id: source_id,
        })
    }

    /// Returns the seat selected by the authoritative libseat session.
    pub fn seat_name(&self) -> io::Result<String> {
        self.session
            .try_borrow()
            .map(|session| session.seat_name().to_owned())
            .map_err(|_| io::Error::other("Aurea Session is already borrowed while reading its seat"))
    }

    /// Opens a device through the one authoritative libseat session.
    ///
    /// The returned descriptor token remains tied to this SessionOwner and
    /// must be returned through close_device before Session shutdown.
    pub fn open_device(
        &self,
        path: impl AsRef<Path>,
        access: SessionDeviceAccess,
    ) -> io::Result<SessionDevice> {
        self.session
            .try_borrow_mut()
            .map_err(|_| io::Error::other("Aurea Session is already borrowed during device admission"))?
            .open_device(path, access)
            .map_err(|error| io::Error::other(format!("unable to open session device: {error}")))
    }

    /// Returns a descriptor token to the same Session that issued it.
    ///
    /// The Session validates its private per-instance token identity before
    /// closing the matching libseat registration.
    pub fn close_device(&self, device: SessionDevice) -> io::Result<()> {
        self.session
            .try_borrow_mut()
            .map_err(|_| io::Error::other("Aurea Session is already borrowed during device release"))?
            .close_device(device)
            .map_err(|error| io::Error::other(format!("unable to close session device: {error}")))
    }

    /// Releases any remaining Session registrations after the compositor
    /// runtime has removed the Calloop callback and its duplicated source FD.
    pub fn close(self) -> io::Result<()> {
        let result = self
            .session
            .try_borrow_mut()
            .map_err(|_| io::Error::other("Aurea Session is still borrowed during shutdown"))?
            .close_all_devices()
            .map_err(|error| {
                io::Error::other(format!("unable to close Aurea Session devices: {error}"))
            });
        result
    }
}
