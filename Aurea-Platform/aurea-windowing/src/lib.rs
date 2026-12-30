// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Protocol-independent window and workspace policy services.
//!
//! This crate owns stable window identities, geometry, workspace membership,
//! stacking and focus policy. It must not depend on protocol-server internals, a display server,
//! a renderer or a Linux input backend. Protocol adapters translate
//! client lifecycle events into these service operations and retain their own
//! protocol-resource mappings.

mod geometry;
mod identity;
mod lifecycle;
mod manager;
mod model;
mod placement;
mod workspace;

pub use geometry::{SnapEdge, WindowGeometry, WindowSize};
pub use manager::{
    WindowActivationOutcome, WindowFocusSnapshot, WindowingService, WindowingServiceError,
};
pub use placement::{
    CASCADE_STEP, DEFAULT_MAX_SIZE, DEFAULT_SIZE_PERCENT, WindowPlacementRequest,
};
pub use model::{WindowId, WindowRecord, WindowRelocation, WindowSnapshot, WindowState};
pub use workspace::{WorkspaceId, WorkspaceRegistry};
