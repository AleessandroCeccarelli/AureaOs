// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owned replacement resources for one Display route transition.

mod error;
mod kms_framebuffer;
mod kms_framebuffer_retirement;
mod kms_route;
mod kms_scanout_group;
mod kms_scanout_group_set;
mod kms_scanout_transition;
mod physical_scanout_group;
mod resource;
mod set;

pub use error::DisplayPreparedResourcesError;
pub use kms_framebuffer::DisplayPreparedKmsFramebuffer;
pub use kms_scanout_group::{
    DisplayPreparedKmsScanoutGroup, DisplayPreparedKmsScanoutGroupError,
};
pub use kms_scanout_group_set::{
    DisplayPreparedKmsScanoutGroupSet, DisplayPreparedKmsScanoutGroupSetError,
};
pub use physical_scanout_group::{
    DisplayPhysicalScanoutGroupBatchBindingError, DisplayPhysicalScanoutGroupBindingError,
    DisplayPhysicalScanoutGroupSetPreparationFailure,
    DisplayPhysicalScanoutGroupManager,
    DisplayPreparedPhysicalScanoutGroup,
    DisplayPreparedPhysicalScanoutGroupError,
};
pub use kms_scanout_transition::{
    DisplayPreparedKmsScanoutTransition, DisplayPreparedKmsScanoutTransitionError,
};
pub use kms_route::{
    DisplayNativeRoutePreparationError, DisplayPreparedKmsRouteError,
    DisplayPreparedKmsRouteResources,
};
pub use resource::DisplayPreparedOutputResource;
pub use set::DisplayPreparedResources;
