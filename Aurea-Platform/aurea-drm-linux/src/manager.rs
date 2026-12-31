// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

use crate::{DEFAULT_SEAT, DrmCardCandidate, DrmCardDiscovery, DrmDiscoveryError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmCardInventory {
    seat: String,
    candidates: Vec<DrmCardCandidate>,
    primary: Option<DrmDeviceIdentity>,
}

impl DrmCardInventory {
    pub fn seat(&self) -> &str {
        &self.seat
    }

    pub fn candidates(&self) -> &[DrmCardCandidate] {
        &self.candidates
    }

    pub const fn primary_identity(&self) -> Option<DrmDeviceIdentity> {
        self.primary
    }

    pub fn primary(&self) -> Option<&DrmCardCandidate> {
        let identity = self.primary?;
        self.candidate(identity)
    }

    /// Returns the discovered candidate with this exact kernel device identity.
    pub fn candidate(&self, identity: DrmDeviceIdentity) -> Option<&DrmCardCandidate> {
        self.candidates
            .iter()
            .find(|candidate| candidate.identity() == identity)
    }

    /// Iterates every discovered card except the selected primary candidate.
    ///
    /// These candidates are discovery-only inventory. Returning them here
    /// does not imply Session admission, an open DRM descriptor, Display
    /// ownership, or an active output route.
    pub fn secondary_candidates(&self) -> impl Iterator<Item = &DrmCardCandidate> {
        let primary = self.primary;
        self.candidates
            .iter()
            .filter(move |candidate| Some(candidate.identity()) != primary)
    }

    pub fn secondary_count(&self) -> usize {
        self.secondary_candidates().count()
    }
}

/// Coordinates one read-only scan and deterministic primary-card selection.
pub struct DrmCardInventoryManager {
    discovery: DrmCardDiscovery,
}

impl Default for DrmCardInventoryManager {
    fn default() -> Self {
        Self::new(DEFAULT_SEAT)
    }
}

impl DrmCardInventoryManager {
    pub fn new(seat: impl Into<String>) -> Self {
        Self {
            discovery: DrmCardDiscovery::new(seat),
        }
    }

    pub fn discover(&self) -> Result<DrmCardInventory, DrmDiscoveryError> {
        let candidates = self.discovery.scan()?;
        let primary = candidates
            .iter()
            .find(|candidate| candidate.is_boot_vga())
            .or_else(|| candidates.first())
            .map(DrmCardCandidate::identity);

        Ok(DrmCardInventory {
            seat: self.discovery.seat().to_owned(),
            candidates,
            primary,
        })
    }
}
