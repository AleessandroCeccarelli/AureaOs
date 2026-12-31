// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;
use aurea_drm_linux::DrmCardCandidate;

use super::error::DisplayOwnerReconciliationError;

/// Pure reconciliation result. It never opens a device or mutates ownership.
pub(crate) struct DisplayOwnerReconciliationPlan {
    pub(crate) candidates_to_admit: Vec<DrmCardCandidate>,
    pub(crate) owners_to_teardown: Vec<DrmDeviceIdentity>,
    pub(crate) retained_owners: Vec<DrmDeviceIdentity>,
}

impl DisplayOwnerReconciliationPlan {
    pub(crate) fn new(
        candidates_to_admit: Vec<DrmCardCandidate>,
        owners_to_teardown: Vec<DrmDeviceIdentity>,
        retained_owners: Vec<DrmDeviceIdentity>,
    ) -> Self {
        Self {
            candidates_to_admit,
            owners_to_teardown,
            retained_owners,
        }
    }

    pub(crate) fn is_noop(&self) -> bool {
        self.candidates_to_admit.is_empty() && self.owners_to_teardown.is_empty()
    }

    pub(crate) fn validate(&self) -> Result<(), DisplayOwnerReconciliationError> {
        let mut seen = std::collections::HashSet::new();
        for candidate in &self.candidates_to_admit {
            let identity = candidate.identity();
            if !seen.insert(identity) {
                return Err(DisplayOwnerReconciliationError::DuplicateRequestedDevice(identity));
            }
        }
        Ok(())
    }
}
