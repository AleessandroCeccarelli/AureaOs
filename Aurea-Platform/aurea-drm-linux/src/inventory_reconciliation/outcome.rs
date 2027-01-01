// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

use crate::DrmCardCandidate;

/// Identity-level changes between two complete seat-scoped inventory scans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmCardInventoryDelta {
    pub(crate) added: Vec<DrmCardCandidate>,
    pub(crate) removed: Vec<DrmCardCandidate>,
    pub(crate) retained: Vec<DrmDeviceIdentity>,
    pub(crate) previous_primary: Option<DrmDeviceIdentity>,
    pub(crate) current_primary: Option<DrmDeviceIdentity>,
}

impl DrmCardInventoryDelta {
    pub fn added(&self) -> &[DrmCardCandidate] {
        &self.added
    }

    pub fn removed(&self) -> &[DrmCardCandidate] {
        &self.removed
    }

    pub fn retained(&self) -> &[DrmDeviceIdentity] {
        &self.retained
    }

    pub const fn previous_primary(&self) -> Option<DrmDeviceIdentity> {
        self.previous_primary
    }

    pub const fn current_primary(&self) -> Option<DrmDeviceIdentity> {
        self.current_primary
    }

    pub fn primary_changed(&self) -> bool {
        self.previous_primary != self.current_primary
    }

    pub fn contains(&self, identity: DrmDeviceIdentity) -> bool {
        self.added
            .iter()
            .any(|candidate| candidate.identity() == identity)
            || self.retained.contains(&identity)
    }
}
