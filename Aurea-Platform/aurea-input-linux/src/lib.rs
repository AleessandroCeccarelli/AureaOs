// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Linux-specific libinput integration owned by AureaOS.
//!
//! This crate deliberately does not depend on Smithay. It owns the direct
//! libinput context boundary; the compositor supplies session device access
//! through the LinuxInputSession trait.

mod session;

pub use session::{LinuxInputError, LinuxInputSession, create_context};
