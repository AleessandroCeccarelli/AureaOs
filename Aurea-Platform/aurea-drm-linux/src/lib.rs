// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Linux DRM discovery, separated from session-mediated device access.
//!
//! This crate discovers seat-scoped DRM card-node candidates only. It never
//! opens a device node, creates a DRM client, or owns a session registration.

mod discovery;
mod error;
mod manager;
mod monitor;
mod seat_filter;

pub use discovery::{DrmCardCandidate, DrmCardDiscovery};
pub use error::DrmDiscoveryError;
pub use manager::{DrmCardInventory, DrmCardInventoryManager};
pub use monitor::{DrmCardHotplugAction, DrmCardHotplugEvent, DrmCardMonitor};
pub use seat_filter::{DEFAULT_SEAT, belongs_to_seat};
