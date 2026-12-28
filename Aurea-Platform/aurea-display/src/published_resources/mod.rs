// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinated ownership transfer for resources belonging to published routes.

mod error;
mod preflight;
mod staging;

pub use error::DisplayPublishedResourcePreflightError;
pub use preflight::{DisplayPublishedResourcePreflight, DisplayPublishedResourceRoute};
pub use staging::{
    DisplayPublishedResourceStaging, DisplayPublishedResourceStagingError,
    DisplayPublishedResourceStagingFailure, DisplayStagedPublishedRoute,
};
