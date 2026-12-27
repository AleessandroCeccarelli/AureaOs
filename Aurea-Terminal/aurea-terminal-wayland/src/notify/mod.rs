// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal notifications
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tells the user about long commands that finished while they were elsewhere.
//!
//! Terminal only produces notifications through the shared
//! `NotificationProvider` contract of `aurea-desktop-api`; presentation,
//! history and Do Not Disturb belong to the system service. Files: `tracker`
//! (which command ran how long), `message` (wording).

mod links;
mod message;
mod tracker;

pub use links::{Activation, MAX_TRACKED, NotificationLinks};
pub use message::{SHOW_ACTION, command_finished_request, format_duration};
pub use tracker::{CommandReport, LongCommandTracker};
