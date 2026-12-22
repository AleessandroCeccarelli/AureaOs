// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Linux-specific libinput integration owned by AureaOS.
//!
//! This crate deliberately does not depend on Smithay. It owns the direct
//! libinput context boundary, session-mediated device access and Calloop event
//! source. The compositor remains responsible for translating raw provider
//! events into AureaOS domain events.

mod backend;
mod session;

pub use backend::LinuxInputBackend;
pub use session::{LinuxInputError, LinuxInputSession, create_context};
