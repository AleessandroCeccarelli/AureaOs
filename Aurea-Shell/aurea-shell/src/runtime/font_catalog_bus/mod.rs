// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session D-Bus transport boundary for the shared font catalog.

mod interface;
mod permission_interface;
pub(crate) mod quota;
mod session;
mod signals;
pub(crate) mod platform;

pub(crate) use session::DesktopBusSession;
