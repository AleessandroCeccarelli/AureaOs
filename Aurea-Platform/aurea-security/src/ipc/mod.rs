// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield local IPC
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private local IPC boundary for Aurea Shield.

mod broker;
mod protocol;
mod server;

pub use broker::{ShieldBrokerError, ShieldBrokerPolicy, ShieldScanBroker};
pub use server::ShieldIpcServer;
