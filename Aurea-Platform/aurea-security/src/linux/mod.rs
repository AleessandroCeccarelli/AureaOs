// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux security adapters
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only adapters over Linux kernel interfaces.

mod process_identity;

pub use process_identity::{LinuxProcessIdentityResolver, ProcessIdentityError};
