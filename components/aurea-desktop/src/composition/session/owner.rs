// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the one Aurea Session instance attached to the compositor event loop.

use std::{cell::RefCell, collections::VecDeque, io, rc::Rc};

use aurea_compositor::service::{CompositorSourceId, WaylandCompositorService};
use aurea_session::{AureaSession, SessionDevice, SessionDeviceAccess, SessionEvent};

use super::diagnostics::SessionTeardownReport;
use std::path::Path;

use super::coordinator::dispatch::collect_session_events;

/// Composition-owned handle to the authoritative libseat session.
///
/// This value and its callback remain on the compositor worker thread.
/// The compositor runtime owns removal of the registered Calloop source;
/// its `run_until` contract removes every domain source before returning.
pub struct SessionOwner {
    session: Rc<RefCell<AureaSession>>,
    source_id: Option<CompositorSourceId>,
    pending_transitions: Rc<RefCell<VecDeque<SessionEvent>>>,
}

impl SessionOwner {
    /// Opens one system seat and registers its readiness source on the
    /// compositor's existing Calloop loop.
    pub fn register(runtime: &mut WaylandCompositorService) -> io::Result<Self> {
        let mut session = AureaSession::open()
            .map_err(|error| io::Error::other(format!("unable to open Aurea Session: {error}")))?;
        let source = session.create_event_source().map_err(|error| {
            io::Error::other(format!("unable to create Aurea Session source: {error}"))
        })?;
        let session = Rc::new(RefCell::new(session));
        let callback_session = Rc::clone(&session);
        let pending_transitions = Rc::new(RefCell::new(VecDeque::new()));
        let callback_transitions = Rc::clone(&pending_transitions);

        let source_id = runtime
            .register_source(source, move |_, _, _| {
                let transitions = collect_session_events(&callback_session)?;
                callback_transitions
                    .try_borrow_mut()
                    .map_err(|_| io::Error::other("Session transition queue is already borrowed"))?
                    .extend(transitions);
                Ok(calloop::PostAction::Continue)
            })
            .map_err(|error| {
                io::Error::other(format!("unable to register Aurea Session source: {error}"))
            })?;

        Ok(Self {
            session,
            source_id: Some(source_id),
            pending_transitions,
        })
    }

    /// Drains transitions collected by the Calloop callback.
    ///
    /// The callback only appends events. The composition root consumes this
    /// queue from the post-dispatch hook, after all event-source callbacks
    /// have returned and without holding the Session borrow.
    pub fn take_pending_transitions(&self) -> io::Result<Vec<SessionEvent>> {
        let mut pending = self.pending_transitions.try_borrow_mut().map_err(|_| {
            io::Error::other("Session transition queue is already borrowed while draining")
        })?;
        Ok(pending.drain(..).collect())
    }

    /// Returns the seat selected by the authoritative libseat session.
    pub fn seat_name(&self) -> io::Result<String> {
        self.session
            .try_borrow()
            .map(|session| session.seat_name().to_owned())
            .map_err(|_| {
                io::Error::other("Aurea Session is already borrowed while reading its seat")
            })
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
            .map_err(|_| {
                io::Error::other("Aurea Session is already borrowed during device admission")
            })?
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
            .map_err(|_| {
                io::Error::other("Aurea Session is already borrowed during device release")
            })?
            .close_device(device)
            .map_err(|error| io::Error::other(format!("unable to close session device: {error}")))
    }

    /// Removes the exact Session readiness source before Session descriptors
    /// are closed. The runtime's final registry cleanup remains a fallback.
    pub fn unregister_source<State: 'static>(
        &mut self,
        control: &aurea_compositor::service::CompositorSourceControl<State>,
    ) -> io::Result<()> {
        if let Some(source_id) = self.source_id {
            control.unregister_source(source_id).map_err(|error| {
                io::Error::other(format!(
                    "unable to unregister Aurea Session source: {error}"
                ))
            })?;
            self.source_id = None;
        }
        Ok(())
    }

    /// Returns an immutable diagnostic snapshot of unresolved registrations.
    pub fn teardown_report(&self) -> io::Result<SessionTeardownReport> {
        self.session
            .try_borrow()
            .map(|session| {
                SessionTeardownReport::from_close_failures(session.unresolved_close_failures())
            })
            .map_err(|_| {
                io::Error::other(
                    "Aurea Session is already borrowed while collecting teardown diagnostics",
                )
            })
    }

    /// Attempts to close the remaining Session registrations after the
    /// compositor runtime has removed the Calloop callback and its duplicated
    /// source FD.
    ///
    /// The owner is borrowed rather than consumed so a failed RefCell borrow
    /// or unresolved close result cannot destroy the composition's reference
    /// to the authoritative Session. The caller must retain this owner when
    /// the method returns an error.
    ///
    /// A libseat close failure is represented by AureaSession as an unresolved
    /// registration. The underlying libseat handle has already been consumed,
    /// so calling this method again reports that unresolved state; it does
    /// not pretend that the failed close can be retried.
    pub fn close(&mut self) -> io::Result<()> {
        self.session
            .try_borrow_mut()
            .map_err(|_| io::Error::other("Aurea Session is still borrowed during shutdown"))?
            .close_all_devices()
            .map_err(|error| {
                io::Error::other(format!("unable to close Aurea Session devices: {error}"))
            })
    }
}
