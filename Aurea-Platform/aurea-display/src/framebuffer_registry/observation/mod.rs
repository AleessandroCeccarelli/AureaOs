// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Physical scanout observation correlated with retained framebuffer ownership.

mod error;
mod evidence;
mod manager;

pub use error::DisplayScanoutFramebufferObservationError;
pub use evidence::{
    DisplayOwnedScanoutFramebufferEvidence, DisplayScanoutFramebufferObservation,
    DisplayUnownedScanoutFramebufferObservation,
};
pub use manager::DisplayScanoutFramebufferObservationManager;
