// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Canonical atomic request construction, validation and submission.

mod linux_uapi;
mod modeset;
mod properties;
mod request;
mod scanout_disable;
mod scanout_disable_batch_submit;
mod scanout_disable_submit;
mod validation;

pub use linux_uapi::submit_atomic_request_with_token;
pub use modeset::{
    KmsModesetBuildError, KmsModesetProperties, build_modeset_writes, build_prepared_modeset_writes,
};
pub use properties::{KmsAtomicPropertyError, resolve_atomic_property};
pub use request::{
    AureaAtomicRequest, DrmAtomicBuildError, DrmAtomicPropertyWrite, build_atomic_request,
    merge_atomic_property_writes, property_handle_from_id, property_write,
};
pub use scanout_disable::{
    KmsConnectorStateBinding, KmsScanoutDisableBatchPlan, KmsScanoutDisableBuildError,
    KmsScanoutDisableObjects, KmsScanoutDisablePlan, KmsScanoutDisableValidationError,
    ValidatedScanoutDisableBatchRequest, ValidatedScanoutDisableRequest,
    build_scanout_disable_batch_plan, build_scanout_disable_batch_plan_for_crtcs,
    build_scanout_disable_plan, scanout_disable_batch_crtcs, validate_scanout_disable_batch_plan,
    validate_scanout_disable_plan,
};
pub use scanout_disable_batch_submit::{
    KmsScanoutDisableBatchCompletion, submit_scanout_disable_batch_blocking,
};
pub use scanout_disable_submit::{KmsScanoutDisableCompletion, submit_scanout_disable_blocking};
pub use validation::{
    KmsAtomicRequestBindingError, KmsCrtcStateBinding, KmsCrtcStateChange, KmsCrtcStateChangeError,
    KmsPlaneStateBinding, KmsPlaneStateChange, KmsPlaneStateChangeError, ValidatedAtomicRequest,
    test_atomic_request, validate_atomic_request,
};
