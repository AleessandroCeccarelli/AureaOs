// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Public facade for the modular window-style contract.
//! Keep policy, appearance values and publication mechanics in focused modules.

#[path = "window_style/mod.rs"]
mod implementation;

pub use implementation::*;
