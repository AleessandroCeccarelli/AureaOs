// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Collects Session transitions without acknowledging or applying them.

use std::{cell::RefCell, io, rc::Rc};

use aurea_session::{AureaSession, SessionEvent};

/// Dispatches libseat and returns transitions after releasing the Session borrow.
///
/// This function deliberately does not acknowledge Pause. The composition root
/// must coordinate every registered Session participant before that operation.
pub(crate) fn collect_session_events(
    session: &Rc<RefCell<AureaSession>>,
) -> io::Result<Vec<SessionEvent>> {
    let mut session = session
        .try_borrow_mut()
        .map_err(|_| io::Error::other("Aurea Session is already borrowed during dispatch"))?;
    session
        .dispatch()
        .map_err(|error| io::Error::other(format!("Aurea Session dispatch failed: {error}")))
}
