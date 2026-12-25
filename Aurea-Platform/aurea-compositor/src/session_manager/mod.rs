// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session lifecycle coordination for the native compositor.

mod error;
mod manager;

pub use error::SessionManagerError;
pub use manager::SessionManager;
