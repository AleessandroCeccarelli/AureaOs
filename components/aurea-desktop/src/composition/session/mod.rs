// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owner-thread composition of the authoritative Aurea Session.

mod coordinator;
mod diagnostics;
mod owner;

pub use diagnostics::{
    SessionResourceOwner, SessionTeardownIssue, SessionTeardownOutcome,
    SessionTeardownPhase, SessionTeardownReport, SessionRetryability,
};

pub use owner::SessionOwner;
