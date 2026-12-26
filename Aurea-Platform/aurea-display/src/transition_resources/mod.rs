// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owned replacement resources for one Display route transition.

mod error;
mod resource;
mod set;

pub use error::DisplayPreparedResourcesError;
pub use resource::DisplayPreparedOutputResource;
pub use set::DisplayPreparedResources;
