// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Display-owned strong references to registered KMS framebuffer guards.

mod error;
mod record;
mod registry;
mod observation;

pub use error::{DisplayFramebufferRegistryError, DisplayFramebufferRetirementError};
pub use record::DisplayFramebufferRecord;
pub use registry::DisplayFramebufferRegistry;
pub use observation::{
    DisplayOwnedScanoutFramebufferEvidence, DisplayScanoutFramebufferObservation,
    DisplayScanoutFramebufferObservationError, DisplayScanoutFramebufferObservationManager,
    DisplayUnownedScanoutFramebufferObservation,
};
