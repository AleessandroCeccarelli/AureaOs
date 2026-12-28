// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dispatches queued Session transitions after releasing the Session borrow.

use std::{cell::RefCell, io, rc::Rc};

use aurea_session::{AureaSession, SessionEvent};

/// Dispatches libseat and handles the currently empty participant inventory.
///
/// No Input or Display consumer is constructed by the current Desktop entry,
/// and no session-managed device is opened here. Therefore the required
/// quiescence set is empty today and a pending Disable can be acknowledged
/// immediately after dispatch returns and the mutable borrow is released.
///
/// When a real session-bound consumer is composed, it must be added to the
/// pause inventory before it can open devices; this empty-inventory path
/// must then be replaced by explicit participant outcomes.
pub(crate) fn dispatch_session_events(session: &Rc<RefCell<AureaSession>>) -> io::Result<()> {
    let transitions = {
        let mut session = session
            .try_borrow_mut()
            .map_err(|_| io::Error::other("Aurea Session is already borrowed during dispatch"))?;
        session
            .dispatch()
            .map_err(|error| io::Error::other(format!("Aurea Session dispatch failed: {error}")))?
    };

    for transition in transitions {
        match transition {
            SessionEvent::Pause => {
                let mut session = session.try_borrow_mut().map_err(|_| {
                    io::Error::other("Aurea Session is borrowed while acknowledging Disable")
                })?;
                session.acknowledge_disable().map_err(|error| {
                    io::Error::other(format!(
                        "Aurea Session Disable acknowledgement failed: {error}"
                    ))
                })?;
            }
            SessionEvent::Activate => {
                // Activation restores seat access only. Domain endpoints remain
                // unavailable until their own consumers reacquire and validate.
            }
        }
    }

    Ok(())
}
