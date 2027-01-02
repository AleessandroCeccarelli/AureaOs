// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield local IPC
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private local IPC boundary for Aurea Shield.

mod broker;
mod client;
mod protocol;
mod server;

pub use broker::{
    BrokerEventRecorder, DenyUnverifiedPreExecutionTriggers, ScanTriggerAuthorizer,
    ShieldBrokerError, ShieldBrokerPolicy, ShieldScanBroker,
};
pub use client::ShieldIpcClient;
pub use server::ShieldIpcServer;

#[cfg(test)]
#[path = "../../tests/unit/shield_ipc_integration.rs"]
mod integration_tests;
