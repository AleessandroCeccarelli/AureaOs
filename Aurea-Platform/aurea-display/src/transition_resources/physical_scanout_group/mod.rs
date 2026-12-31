// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Physical scanout preparation independent from published logical outputs.

mod errors;
mod manager;
mod resources;

pub use errors::{
    DisplayPhysicalScanoutGroupBatchBindingError, DisplayPhysicalScanoutGroupBindingError,
    DisplayPhysicalScanoutGroupSetPreparationFailure,
};
pub use manager::DisplayPhysicalScanoutGroupManager;
pub use resources::{
    DisplayPreparedPhysicalScanoutGroup,
    DisplayPreparedPhysicalScanoutGroupError,
};
