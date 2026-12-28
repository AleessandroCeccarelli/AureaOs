// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! TEST_ONLY validation of prepared physical scanout disable requests.

use std::os::fd::AsFd;

use crate::LinuxDrmDevice;

use super::super::request::build_atomic_request;
use super::super::validation::{ValidatedAtomicRequest, validate_atomic_request};
use super::errors::KmsScanoutDisableValidationError;
use super::types::{KmsScanoutDisablePlan, ValidatedScanoutDisableRequest};

/// Builds and TEST_ONLY-validates the exact immutable write set in a disable plan.
/// This does not submit a real commit and does not prove that scanout changed.
pub fn validate_scanout_disable_plan<F: AsFd>(
    device: &LinuxDrmDevice<F>,
    plan: &KmsScanoutDisablePlan,
) -> Result<ValidatedScanoutDisableRequest, KmsScanoutDisableValidationError> {
    if device.identity() != plan.device_identity {
        return Err(KmsScanoutDisableValidationError::DeviceIdentityMismatch {
            expected: plan.device_identity,
            actual: device.identity(),
        });
    }
    let request = build_atomic_request(&plan.writes)
        .map_err(KmsScanoutDisableValidationError::RequestBuild)?;
    let validated = validate_atomic_request(device, &request, true)
        .map_err(KmsScanoutDisableValidationError::KernelTestOnly)?;

    let crtc_changes = validated
        .changed_crtc_states(&[plan.crtc_binding])
        .map_err(KmsScanoutDisableValidationError::CrtcState)?;
    if crtc_changes
        .iter()
        .any(|change| change.target_active != 0 || change.target_mode_blob != 0)
    {
        return Err(KmsScanoutDisableValidationError::NonZeroCrtcTarget {
            crtc_id: plan.crtc_binding.crtc.raw(),
        });
    }

    let plane_changes = validated
        .changed_plane_states(&plan.plane_bindings)
        .map_err(KmsScanoutDisableValidationError::PlaneState)?;
    if let Some(change) = plane_changes
        .iter()
        .find(|change| change.target_framebuffer != 0 || change.target_crtc != 0)
    {
        return Err(KmsScanoutDisableValidationError::NonZeroPlaneTarget {
            plane_id: change.plane.raw(),
        });
    }
    Ok(ValidatedScanoutDisableRequest {
        device_identity: plan.device_identity,
        device_generation: plan.device_generation,
        request: validated,
        crtc_id: plan.crtc_binding.crtc,
    })
}
