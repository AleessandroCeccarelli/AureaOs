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
        self.candidates
            .iter()
            .find(|candidate| candidate.identity() == identity)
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
