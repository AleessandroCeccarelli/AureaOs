// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;
use aurea_drm_linux::DrmCardCandidate;


/// Pure reconciliation result. It never opens a device or mutates ownership.
pub(crate) struct DisplayOwnerReconciliationPlan {
    pub(crate) primary: Option<DrmDeviceIdentity>,
    pub(crate) candidates_to_admit: Vec<DrmCardCandidate>,
    pub(crate) owners_to_teardown: Vec<DrmDeviceIdentity>,
    pub(crate) retained_owners: Vec<DrmDeviceIdentity>,
}

impl DisplayOwnerReconciliationPlan {
    pub(crate) fn new(
        primary: Option<DrmDeviceIdentity>,
        candidates_to_admit: Vec<DrmCardCandidate>,
        owners_to_teardown: Vec<DrmDeviceIdentity>,
        retained_owners: Vec<DrmDeviceIdentity>,
    ) -> Self {
        Self {
            primary,
            candidates_to_admit,
            owners_to_teardown,
            retained_owners,
        }
    }

    pub(crate) fn is_noop(&self) -> bool {
        self.candidates_to_admit.is_empty() && self.owners_to_teardown.is_empty()
    }
}
