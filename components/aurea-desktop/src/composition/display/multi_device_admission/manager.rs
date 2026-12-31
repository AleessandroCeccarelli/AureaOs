// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use std::collections::HashSet;

use aurea_drm::DrmDeviceIdentity;
use aurea_drm_linux::DrmCardInventory;

use super::super::gpu_policy::{DisplayGpuPolicyError, DisplayGpuPolicyManager, DisplayGpuRolePolicy};

use super::error::DisplayMultiDeviceAdmissionError;
use super::plan::DisplayDeviceAdmissionPlan;

/// Distinguishes role-policy rejection from inventory admission validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DisplayGpuAdmissionPlanError {
    Policy(DisplayGpuPolicyError),
    Admission(DisplayMultiDeviceAdmissionError),
}

/// Builds an explicit multi-device admission plan without opening devices.
pub(crate) struct DisplayMultiDeviceAdmissionManager;

impl DisplayMultiDeviceAdmissionManager {
    /// Executes a prepared plan through the authoritative Session and the
    /// existing compositor source registry. Partial rollback failures remain
    /// owned by the returned outcome.
    pub(crate) fn execute<State: 'static>(
        plan: &DisplayDeviceAdmissionPlan,
        control: &aurea_compositor::service::CompositorSourceControl<State>,
        session: &super::super::super::session::SessionOwner,
    ) -> super::outcome::DisplayMultiDeviceAdmissionOutcome {
        super::executor::DisplayMultiDeviceAdmissionExecutor::execute(
            plan, control, session,
        )
    }

    /// Resolves an explicit GPU role policy, then builds the ordinary
    /// validated admission plan. Role selection remains separate from device
    /// opening and does not infer hardware classes from discovery ordering.
    pub(crate) fn prepare_with_gpu_policy(
        inventory: &DrmCardInventory,
        policy: &DisplayGpuRolePolicy,
    ) -> Result<DisplayDeviceAdmissionPlan, DisplayGpuAdmissionPlanError> {
        let selection = DisplayGpuPolicyManager::resolve(inventory, policy)
            .map_err(DisplayGpuAdmissionPlanError::Policy)?;
        let secondary = selection.secondary_identities();
        Self::prepare(inventory, &secondary)
            .map_err(DisplayGpuAdmissionPlanError::Admission)
    }

    /// Includes the inventory primary and only the explicitly selected
    /// secondary identities. Every candidate must belong to the inventory seat.
    pub(crate) fn prepare(
        inventory: &DrmCardInventory,
        requested_secondary: &[DrmDeviceIdentity],
    ) -> Result<DisplayDeviceAdmissionPlan, DisplayMultiDeviceAdmissionError> {
        let primary = inventory.primary_identity();
        let mut requested = HashSet::with_capacity(requested_secondary.len());

        for identity in requested_secondary {
            if !requested.insert(*identity) {
                return Err(
                    DisplayMultiDeviceAdmissionError::DuplicateRequestedDevice(*identity),
                );
            }
            if Some(*identity) == primary {
                return Err(
                    DisplayMultiDeviceAdmissionError::PrimaryRequestedAsSecondary(*identity),
                );
            }
            let Some(candidate) = inventory.candidate(*identity) else {
                return Err(
                    DisplayMultiDeviceAdmissionError::RequestedDeviceNotInInventory(*identity),
                );
            };
            if candidate.seat() != inventory.seat() {
                return Err(DisplayMultiDeviceAdmissionError::CandidateSeatMismatch {
                    identity: *identity,
                });
            }
        }

        if let Some(identity) = primary {
            let Some(candidate) = inventory.candidate(identity) else {
                return Err(
                    DisplayMultiDeviceAdmissionError::PrimaryIdentityUnavailable(identity),
                );
            };
            if candidate.seat() != inventory.seat() {
                return Err(DisplayMultiDeviceAdmissionError::CandidateSeatMismatch { identity });
            }
        }

        let mut candidates = Vec::with_capacity((if primary.is_some() { 1 } else { 0 }) + requested.len());
        if let Some(candidate) = inventory.primary() {
            candidates.push(candidate.clone());
        }
        let mut secondary = requested_secondary.to_vec();
        secondary.sort_unstable();
        for identity in secondary {
            if let Some(candidate) = inventory.candidate(identity) {
                candidates.push(candidate.clone());
            }
        }

        Ok(DisplayDeviceAdmissionPlan::new(primary, candidates))
    }
}
