// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Session-wide application permission authority.

mod manager;
mod session_lifecycle;

pub use manager::SystemPermissionManager;
