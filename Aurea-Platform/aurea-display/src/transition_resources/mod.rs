// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owned replacement resources for one Display route transition.

mod error;
mod kms_framebuffer;
mod kms_framebuffer_retirement;
mod resource;
mod kms_route;
mod set;

pub use error::DisplayPreparedResourcesError;
pub use kms_framebuffer::DisplayPreparedKmsFramebuffer;
pub use resource::DisplayPreparedOutputResource;
pub use kms_route::{
    DisplayNativeRoutePreparationError, DisplayPreparedKmsRouteError,
    DisplayPreparedKmsRouteResources,
};
pub use set::DisplayPreparedResources;
