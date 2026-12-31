// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::{DrmCardCandidate, DrmCardInventory};

use super::outcome::DrmCardInventoryDelta;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrmCardInventoryReconciliationError {
    SeatMismatch { previous: String, current: String },
}

/// Compares two complete inventory snapshots without opening or owning devices.
pub struct DrmCardInventoryReconciliationManager;

impl DrmCardInventoryReconciliationManager {
    pub fn reconcile(
        previous: &DrmCardInventory,
        current: &DrmCardInventory,
    ) -> Result<DrmCardInventoryDelta, DrmCardInventoryReconciliationError> {
        if previous.seat() != current.seat() {
            return Err(DrmCardInventoryReconciliationError::SeatMismatch {
                previous: previous.seat().to_owned(),
                current: current.seat().to_owned(),
            });
        }

        let mut added = Vec::new();
        let mut removed = Vec::new();
        let mut retained = Vec::new();

        for candidate in current.candidates() {
            if previous.candidate(candidate.identity()).is_some() {
                retained.push(candidate.identity());
            } else {
                added.push(candidate.clone());
            }
        }

        for candidate in previous.candidates() {
            if current.candidate(candidate.identity()).is_none() {
                removed.push(candidate.clone());
            }
        }

        retained.sort_unstable();
        added.sort_by_key(DrmCardCandidate::identity);
        removed.sort_by_key(DrmCardCandidate::identity);

        Ok(DrmCardInventoryDelta {
            added,
            removed,
            retained,
            previous_primary: previous.primary_identity(),
            current_primary: current.primary_identity(),
        })
    }
}
