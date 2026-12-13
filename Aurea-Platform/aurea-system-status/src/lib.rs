// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-scoped, modular providers for desktop system status.
//!
//! Provider workers publish technology-independent snapshots. Shell and the
//! compositor never perform D-Bus discovery or hardware probing themselves.

pub mod network;

pub use network::{NetworkManagerMonitor, NetworkStatusEvent};
