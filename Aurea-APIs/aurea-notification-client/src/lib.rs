// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Application-side `NotificationProvider`.
//!
//! Applications reach the AureaOS notification service through the standard
//! `org.freedesktop.Notifications` interface on the session bus, like any
//! other Linux application. Identity, rate limiting and presentation belong
//! to the service; this client only submits requests and never blocks the
//! caller for longer than [`CALL_TIMEOUT`].

mod events;
mod listener;
mod provider;
mod translate;
mod worker;

pub use events::{CloseReason, NotificationEvent};
pub use provider::FreedesktopNotificationProvider;

use std::time::Duration;

/// Longest time a publish or dismiss may wait for the service.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(2);
