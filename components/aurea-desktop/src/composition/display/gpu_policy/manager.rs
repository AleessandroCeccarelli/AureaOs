// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use std::collections::HashSet;

use aurea_drm::DrmDeviceIdentity;
use aurea_drm_linux::DrmCardInventory;

use super::error::DisplayGpuPolicyError;
use super::policy::DisplayGpuRolePolicy;

/// Validated exact-identity selection for one complete seat inventory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DisplayGpuAdmissionSelection {
    primary: Option<DrmDeviceIdentity>,
    secondary: Vec<DrmDeviceIdentity>,
}

impl DisplayGpuAdmissionSelection {
    pub(crate) const fn primary(&self) -> Option<DrmDeviceIdentity> {
        self.primary
    }

    pub(crate) fn secondary(&self) -> &[DrmDeviceIdentity] {
        &self.secondary
    }
}

/// Resolves explicit GPU role intent without opening devices or changing owners.
pub(crate) struct DisplayGpuPolicyManager;

impl DisplayGpuPolicyManager {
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
            let _configured_role = assignment.role();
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
            secondary.push(identity);
        }

        Ok(DisplayGpuAdmissionSelection { primary, secondary })
    }
}
