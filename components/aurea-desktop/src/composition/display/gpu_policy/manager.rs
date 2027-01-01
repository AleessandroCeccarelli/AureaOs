// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use std::collections::HashSet;

use aurea_drm::DrmDeviceIdentity;
use aurea_drm_linux::DrmCardInventory;

use super::super::topology::DisplayTransportTopologyObservation;
use super::error::DisplayGpuPolicyError;
use super::evidence::{DisplayGpuHardwareEvidence, DisplayGpuHardwareEvidenceManager};
use super::policy::{DisplayGpuRoleAssignment, DisplayGpuRolePolicy};
use super::transport_evidence::{
    DisplayGpuThunderboltEvidence, DisplayGpuThunderboltEvidenceManager,
};

/// Validated exact-identity selection for one complete seat inventory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DisplayGpuAdmissionSelection {
    primary: Option<DrmDeviceIdentity>,
    secondary: Vec<DisplayGpuRoleAssignment>,
}

impl DisplayGpuAdmissionSelection {
    pub(crate) const fn primary(&self) -> Option<DrmDeviceIdentity> {
        self.primary
    }

    pub(crate) fn secondary(&self) -> &[DisplayGpuRoleAssignment] {
        &self.secondary
    }

    pub(crate) fn secondary_identities(&self) -> Vec<DrmDeviceIdentity> {
        self.secondary
            .iter()
            .map(|assignment| assignment.identity())
            .collect()
    }
}

/// Resolves explicit GPU role intent without opening devices or changing owners.
pub(crate) struct DisplayGpuPolicyManager;

impl DisplayGpuPolicyManager {
    /// Captures hardware facts from one complete seat inventory.
    /// Observation does not classify devices or alter admission policy.
    pub(crate) fn observe_hardware(
        inventory: &DrmCardInventory,
    ) -> Vec<DisplayGpuHardwareEvidence> {
        DisplayGpuHardwareEvidenceManager::collect(inventory)
    }

    /// Correlates every inventory GPU with the already captured global transport snapshot.
    /// This is observation only; it does not change role policy or admit devices.
    pub(crate) fn observe_transport(
        inventory: &DrmCardInventory,
        transport: &DisplayTransportTopologyObservation,
    ) -> Vec<DisplayGpuThunderboltEvidence> {
        let hardware = Self::observe_hardware(inventory);
        DisplayGpuThunderboltEvidenceManager::correlate(&hardware, transport)
    }

    pub(crate) fn resolve(
        inventory: &DrmCardInventory,
        policy: &DisplayGpuRolePolicy,
    ) -> Result<DisplayGpuAdmissionSelection, DisplayGpuPolicyError> {
        let maximum = policy.maximum_admitted_devices();
        if maximum == 0 {
            return Err(DisplayGpuPolicyError::ZeroDeviceCapacity);
        }

        let primary = inventory.primary_identity();
        let requested = policy.secondary();
        let admitted_count = (if primary.is_some() { 1_usize } else { 0_usize })
            .checked_add(requested.len())
            .ok_or(DisplayGpuPolicyError::CapacityExceeded {
                requested: usize::MAX,
                maximum,
            })?;
        if admitted_count > maximum {
            return Err(DisplayGpuPolicyError::CapacityExceeded {
                requested: admitted_count,
                maximum,
            });
        }

        let mut seen = HashSet::with_capacity(requested.len());
        let mut secondary = Vec::with_capacity(requested.len());
        for assignment in requested {
            let identity = assignment.identity();
            let role = assignment.role();
            if !seen.insert(identity) {
                return Err(DisplayGpuPolicyError::DuplicateDevice(identity));
            }
            if Some(identity) == primary {
                return Err(DisplayGpuPolicyError::PrimaryAssignedAsSecondary(identity));
            }
            let Some(candidate) = inventory.candidate(identity) else {
                return Err(DisplayGpuPolicyError::DeviceNotInInventory(identity));
            };
            if candidate.seat() != inventory.seat() {
                return Err(DisplayGpuPolicyError::CandidateSeatMismatch(identity));
            }
            secondary.push(DisplayGpuRoleAssignment::new(identity, role));
        }

        Ok(DisplayGpuAdmissionSelection { primary, secondary })
    }
}
