// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Physical scanout preparation independent from published logical outputs.

mod manager;
mod resources;

pub use manager::{
    DisplayPhysicalScanoutGroupBatchBindingError, DisplayPhysicalScanoutGroupBindingError,
    DisplayPhysicalScanoutGroupManager,
};
pub use resources::{
    DisplayPreparedPhysicalScanoutGroup,
    DisplayPreparedPhysicalScanoutGroupError,
};
