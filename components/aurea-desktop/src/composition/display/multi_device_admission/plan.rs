// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;
use aurea_drm_linux::DrmCardCandidate;

/// Immutable, side-effect-free admission order for one seat inventory.
///
/// The primary candidate is always first when present. Secondary candidates
/// appear only when their exact identities were explicitly requested by policy.
pub(crate) struct DisplayDeviceAdmissionPlan {
    primary: Option<DrmDeviceIdentity>,
    candidates: Vec<DrmCardCandidate>,
}

impl DisplayDeviceAdmissionPlan {
    pub(crate) fn new(
        primary: Option<DrmDeviceIdentity>,
        candidates: Vec<DrmCardCandidate>,
    ) -> Self {
        Self {
            primary,
            candidates,
        }
    }

    pub(crate) const fn primary(&self) -> Option<DrmDeviceIdentity> {
        self.primary
    }

    pub(crate) fn candidates(&self) -> &[DrmCardCandidate] {
        &self.candidates
    }

    pub(crate) fn identities(&self) -> impl Iterator<Item = DrmDeviceIdentity> + '_ {
        self.candidates.iter().map(DrmCardCandidate::identity)
    }

    pub(crate) fn secondary_identities(&self) -> impl Iterator<Item = DrmDeviceIdentity> + '_ {
        self.candidates
            .iter()
            .filter(move |candidate| Some(candidate.identity()) != self.primary)
            .map(DrmCardCandidate::identity)
    }
}
