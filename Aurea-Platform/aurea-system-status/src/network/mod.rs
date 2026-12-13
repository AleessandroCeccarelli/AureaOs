// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Network status provider boundary and Fedora NetworkManager adapter.

mod network_manager;

pub use network_manager::{NetworkManagerMonitor, NetworkStatusEvent};
