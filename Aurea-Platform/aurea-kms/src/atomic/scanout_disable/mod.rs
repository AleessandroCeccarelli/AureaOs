// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Physical scanout disable preparation, validation and typed results.

mod builder;
mod errors;
mod types;
mod validate;

pub use builder::build_scanout_disable_plan;
pub use errors::{KmsScanoutDisableBuildError, KmsScanoutDisableValidationError};
pub use types::{KmsScanoutDisableObjects, KmsScanoutDisablePlan, ValidatedScanoutDisableRequest};
pub use validate::validate_scanout_disable_plan;
