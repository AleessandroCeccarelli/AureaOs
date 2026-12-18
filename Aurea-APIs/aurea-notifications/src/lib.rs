// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! System notification service core.
//!
//! Applications use the `NotificationProvider` contract from `aurea-desktop-api`;
//! this crate is the trusted implementation behind it. See the README for the
//! one-responsibility-per-file layout.

pub mod clock;
pub mod events;
pub mod expiry;
pub mod history;
pub mod ids;
pub mod manager;
pub mod rate_limit;
pub mod record;
pub mod scoped;
pub mod sink;
pub mod source;

pub use clock::{Clock, SystemClock};
pub use manager::{NotificationConfig, NotificationManager};
pub use record::{NotificationRecord, NotificationState};
pub use scoped::ScopedNotifier;
pub use sink::{NullSink, PresentationSink};
pub use source::{NotificationSource, SYSTEM_APP_ID};
