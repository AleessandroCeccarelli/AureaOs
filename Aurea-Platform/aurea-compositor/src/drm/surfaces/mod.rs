// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM output surface ownership split by model, registry and handoff responsibility.

mod error;
mod handoff;
mod manager;
mod model;
mod initialize;
mod topology;

pub use error::DrmSurfaceManagerError;
pub use manager::DrmSurfaceManager;
pub use model::ManagedDrmSurface;
pub(crate) use model::{DrmSurfaceRecovery, DrmSurfaceTransfer};

/// Preserves already-created surfaces when a later output fails initialization.
pub struct DrmSurfaceInitFailure {
    pub partial_manager: Box<DrmSurfaceManager>,
    pub cause: DrmSurfaceManagerError,
}

impl DrmSurfaceInitFailure {
    pub fn into_parts(self) -> (DrmSurfaceManager, DrmSurfaceManagerError) {
        (*self.partial_manager, self.cause)
    }
}
