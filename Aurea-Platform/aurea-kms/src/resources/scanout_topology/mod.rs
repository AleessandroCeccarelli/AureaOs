// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only correlation of physical connector, CRTC and plane scanout state.

mod error;
mod manager;
mod route;

pub use error::DrmScanoutTopologyError;
pub use manager::{DrmScanoutTopologyManager, DrmScanoutTopologySnapshot};
pub use route::{DrmObservedScanoutPlane, DrmObservedScanoutRoute, DrmUnboundScanoutConnector};
