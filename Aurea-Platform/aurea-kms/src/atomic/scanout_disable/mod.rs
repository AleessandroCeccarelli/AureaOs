// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Physical scanout disable preparation, validation and typed results.

mod batch;
mod batch_types;
mod batch_validate;
mod builder;
mod errors;
mod types;
mod validate;

pub use batch::{KmsConnectorStateBinding, KmsScanoutDisableBatchPlan};
pub use batch_types::ValidatedScanoutDisableBatchRequest;
pub use batch_validate::validate_scanout_disable_batch_plan;
pub use batch::{
    build_scanout_disable_batch_plan,
    scanout_disable_batch_crtcs,
};
pub use builder::build_scanout_disable_plan;
pub use errors::{KmsScanoutDisableBuildError, KmsScanoutDisableValidationError};
pub use types::{KmsScanoutDisableObjects, KmsScanoutDisablePlan, ValidatedScanoutDisableRequest};
pub use validate::validate_scanout_disable_plan;
