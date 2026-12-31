// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

use super::super::owner::DisplayDeviceOwner;

/// Result of a sequential admission attempt.
///
/// Owners that could not be shut down during rollback remain owned by this
/// value. The composition root must retain and retry their teardown; dropping
/// this value is not a valid recovery strategy while retained owners exist.
pub(crate) struct DisplayMultiDeviceAdmissionOutcome {
    pub(crate) owners: Vec<DisplayDeviceOwner>,
    pub(crate) admission_failure: Option<(DrmDeviceIdentity, String)>,
    pub(crate) rollback_failures: Vec<(DrmDeviceIdentity, String)>,
}

impl DisplayMultiDeviceAdmissionOutcome {
    pub(crate) fn is_complete(&self) -> bool {
        self.admission_failure.is_none() && self.rollback_failures.is_empty()
    }

    pub(crate) fn retained_owner_identities(&self) -> Vec<DrmDeviceIdentity> {
        self.owners.iter().map(|owner| owner.identity()).collect()
    }
}
