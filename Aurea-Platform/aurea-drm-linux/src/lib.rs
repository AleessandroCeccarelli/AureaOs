// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Linux DRM discovery and hotplug observations, separated from
//! session-mediated device access.
//!
//! This crate discovers seat-scoped DRM card-node candidates and observes
//! typed udev lifecycle events. It never opens a device node, creates a DRM
//! client, or owns a session registration. The monitor remains on its
//! owner-thread consumer and does not mutate Display or KMS state.

mod discovery;
mod inventory_reconciliation;
mod error;
mod manager;
mod monitor;
mod seat_filter;

pub use discovery::{DrmCardCandidate, DrmCardDiscovery, DrmPciDeviceInfo};
pub use error::DrmDiscoveryError;
pub use inventory_reconciliation::{
    DrmCardInventoryDelta, DrmCardInventoryReconciliationError,
    DrmCardInventoryReconciliationManager,
};
pub use manager::{DrmCardInventory, DrmCardInventoryManager};
pub use monitor::{DrmCardHotplugAction, DrmCardHotplugEvent, DrmCardMonitor};
pub use seat_filter::{DEFAULT_SEAT, belongs_to_seat};
