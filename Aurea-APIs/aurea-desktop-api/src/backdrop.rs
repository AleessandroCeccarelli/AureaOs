// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Public facade for the shared backdrop-material contract.

#[path = "backdrop/mod.rs"]
mod implementation;

pub use implementation::*;
