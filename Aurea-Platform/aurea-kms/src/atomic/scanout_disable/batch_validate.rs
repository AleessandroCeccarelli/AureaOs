// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Single-request TEST_ONLY validation for multi-CRTC scanout disable.

use std::os::fd::AsFd;

use crate::LinuxDrmDevice;

use super::super::request::build_atomic_request;
use super::super::validation::validate_atomic_request;
use super::batch::KmsScanoutDisableBatchPlan;
use super::batch_types::ValidatedScanoutDisableBatchRequest;
use super::errors::KmsScanoutDisableValidationError;

fn require_zero_write(
    request: &crate::AureaAtomicRequest,
    object_id: u32,
    property: drm::control::property::Handle,
    crtc: bool,
) -> Result<(), KmsScanoutDisableValidationError> {
    let mut writes = request
        .writes()
        .iter()
        .filter(|write| u32::from(write.object_id()) == object_id && write.property() == property);
    let write = writes.next();
    if writes.next().is_some() {
        return Err(KmsScanoutDisableValidationError::RequestBuild(
            crate::DrmAtomicBuildError::DuplicateProperty {
                object_id,
                property_id: u32::from(property),
            },
        ));
    }
    let Some(write) = write else {
        return Err(KmsScanoutDisableValidationError::RequestBuild(
            crate::DrmAtomicBuildError::EmptyRequest,
        ));
    };
    if u64::from(write.value()) != 0 {
        return Err(if crtc {
            KmsScanoutDisableValidationError::NonZeroCrtcTarget { crtc_id: object_id }
        } else {
            KmsScanoutDisableValidationError::NonZeroPlaneTarget {
                plane_id: object_id,
            }
        });
    }
    Ok(())
}

/// Validates the complete batch with exactly one kernel TEST_ONLY request.
///
/// The resulting token owns the exact combined request and all CRTC/plane
/// bindings. No per-CRTC validation or partial success is exposed.
pub fn validate_scanout_disable_batch_plan<F: AsFd>(
    device: &LinuxDrmDevice<F>,
    plan: &KmsScanoutDisableBatchPlan,
) -> Result<ValidatedScanoutDisableBatchRequest, KmsScanoutDisableValidationError> {
    if device.identity() != plan.device_identity() {
        return Err(KmsScanoutDisableValidationError::DeviceIdentityMismatch {
            expected: plan.device_identity(),
            actual: device.identity(),
        });
    }

    let request = build_atomic_request(plan.writes())
        .map_err(KmsScanoutDisableValidationError::RequestBuild)?;
    let validated = validate_atomic_request(device, &request, true)
        .map_err(KmsScanoutDisableValidationError::KernelTestOnly)?;

    let crtc_changes = validated
        .changed_crtc_states(plan.crtc_bindings())
        .map_err(KmsScanoutDisableValidationError::CrtcState)?;
    if let Some(change) = crtc_changes
        .iter()
        .find(|change| change.target_active != 0 || change.target_mode_blob != 0)
    {
        return Err(KmsScanoutDisableValidationError::NonZeroCrtcTarget {
            crtc_id: change.crtc.raw(),
        });
    }
    for binding in plan.connector_bindings() {
        let mut writes = validated
            .canonical_request()
            .writes()
            .iter()
            .filter(|write| {
                u32::from(write.object_id()) == binding.connector_id
                    && write.property() == binding.crtc_property
            });
        let write = writes.next();
        if writes.next().is_some() || write.is_none() {
            return Err(KmsScanoutDisableValidationError::RequestBuild(
                crate::DrmAtomicBuildError::EmptyRequest,
            ));
        }
        if u64::from(write.expect("checked above").value()) != 0 {
            return Err(KmsScanoutDisableValidationError::NonZeroConnectorTarget {
                connector_id: binding.connector_id,
            });
        }
    }

    for binding in plan.crtc_bindings() {
        require_zero_write(
            validated.canonical_request(),
            binding.crtc.raw(),
            binding.mode_id_property,
            true,
        )?;
        require_zero_write(
            validated.canonical_request(),
            binding.crtc.raw(),
            binding.active_property,
            true,
        )?;
    }

    let plane_changes = validated
        .changed_plane_states(plan.plane_bindings())
        .map_err(KmsScanoutDisableValidationError::PlaneState)?;
    if let Some(change) = plane_changes
        .iter()
        .find(|change| change.target_framebuffer != 0 || change.target_crtc != 0)
    {
        return Err(KmsScanoutDisableValidationError::NonZeroPlaneTarget {
            plane_id: change.plane.raw(),
        });
    }
    for binding in plan.plane_bindings() {
        require_zero_write(
            validated.canonical_request(),
            binding.plane.raw(),
            binding.framebuffer_property,
            false,
        )?;
        require_zero_write(
            validated.canonical_request(),
            binding.plane.raw(),
            binding.crtc_property,
            false,
        )?;
    }

    Ok(ValidatedScanoutDisableBatchRequest {
        device_identity: plan.device_identity(),
        device_generation: plan.device_generation(),
        request: validated,
        crtc_bindings: plan.crtc_bindings().to_vec(),
        connector_bindings: plan.connector_bindings().to_vec(),
        plane_bindings: plan.plane_bindings().to_vec(),
    })
}
