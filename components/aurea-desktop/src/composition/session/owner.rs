// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the one libseat session on the compositor worker thread.

use std::{cell::RefCell, io, rc::Rc};

use aurea_compositor::service::{CompositorSourceId, WaylandCompositorService};
use aurea_session::{AureaSession, SessionEvent};
use calloop::PostAction;

/// Keeps the authoritative session alive for the lifetime of the desktop
/// compositor and registers its readiness source on the compositor's loop.
///
/// At this initial integration boundary no SessionDevice consumers are
/// registered yet. Consequently the Disable path can acknowledge only after
/// the empty participant set has been observed. Input and Display must be
/// registered as explicit participants before they acquire session devices.
pub struct DesktopSessionOwner {
    _session: Rc<RefCell<AureaSession>>,
    _source_id: CompositorSourceId,
}

impl DesktopSessionOwner {
    /// Opens the sole session and attaches its readiness source to the
    /// already-created Wayland compositor loop.
    pub fn register(runtime: &mut WaylandCompositorService) -> io::Result<Self> {
        let mut session = AureaSession::open().map_err(io::Error::other)?;
        let source = session.create_event_source().map_err(io::Error::other)?;
        let session = Rc::new(RefCell::new(session));
        let callback_session = Rc::clone(&session);

        let source_id = runtime
            .register_source(source, move |_event, _metadata, _state| {
                let events = {
                    let mut session = callback_session.try_borrow_mut().map_err(|_| {
                        io::Error::other("Aurea Session is already borrowed during readiness dispatch")
                    })?;
                    session.dispatch().map_err(io::Error::other)?
                };

                // The mutable borrow used by dispatch is deliberately released
                // before handling transitions. Future participant callbacks
                // may need to borrow the same owner to close their devices.
                for event in events {
                    match event {
                        SessionEvent::Pause => {
                            let mut session = callback_session.try_borrow_mut().map_err(|_| {
                                io::Error::other("Aurea Session is already borrowed during Disable")
                            })?;
                            session.acknowledge_disable().map_err(io::Error::other)?;
                        }
                        SessionEvent::Activate => {}
                    }
                }

                Ok(PostAction::Continue)
            })
            .map_err(|error| io::Error::other(format!("unable to register Aurea Session source: {error}")))?;

        Ok(Self {
            _session: session,
            _source_id: source_id,
        })
    }
}
