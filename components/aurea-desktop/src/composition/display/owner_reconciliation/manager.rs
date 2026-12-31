// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use std::collections::HashSet;

use aurea_drm::DrmDeviceIdentity;
use aurea_drm_linux::DrmCardInventory;

use super::error::DisplayOwnerReconciliationError;
use super::plan::DisplayOwnerReconciliationPlan;
use crate::composition::display::ownership::registry::DisplayDeviceOwnerRegistry;

/// Reconciles the explicit desired device set with current inventory and
/// worker-retained Display owners. Secondary devices are never inferred.
pub(crate) struct DisplayOwnerReconciliationManager;

impl DisplayOwnerReconciliationManager {
    pub(crate) fn prepare(
        inventory: &DrmCardInventory,
        requested_secondary: &[DrmDeviceIdentity],
        registry: &DisplayDeviceOwnerRegistry,
    ) -> Result<DisplayOwnerReconciliationPlan, DisplayOwnerReconciliationError> {
        let mut desired = Vec::with_capacity(requested_secondary.len() + 1);
        if let Some(primary) = inventory.primary_identity() {
            desired.push(primary);
        }

        let mut requested = HashSet::with_capacity(requested_secondary.len());
        for identity in requested_secondary {
            if !requested.insert(*identity) {
                return Err(DisplayOwnerReconciliationError::DuplicateRequestedDevice(*identity));
            }
            if inventory.candidate(*identity).is_none() {
                return Err(DisplayOwnerReconciliationError::RequestedDeviceNotInInventory(*identity));
            }
            if !desired.contains(identity) {
                desired.push(*identity);
            }
        }

        desired.sort_unstable();
        let current = inventory
            .candidates()
            .iter()
            .map(|candidate| (candidate.identity(), candidate))
            .collect::<std::collections::HashMap<_, _>>();

        let existing = registry.identities();
        let existing_set = existing.iter().copied().collect::<HashSet<_>>();
        let desired_set = desired.iter().copied().collect::<HashSet<_>>();

        let mut candidates_to_admit = desired
            .iter()
            .filter(|identity| !existing_set.contains(identity))
            .filter_map(|identity| current.get(identity).map(|candidate| (*candidate).clone()))
            .collect::<Vec<_>>();
        candidates_to_admit.sort_by_key(|candidate| candidate.identity());

        let mut owners_to_teardown = existing
            .iter()
            .copied()
            .filter(|identity| !desired_set.contains(identity) || inventory.candidate(*identity).is_none())
            .collect::<Vec<_>>();
        owners_to_teardown.sort_unstable();

        let mut retained_owners = existing
            .iter()
            .copied()
            .filter(|identity| desired_set.contains(identity) && inventory.candidate(*identity).is_some())
            .collect::<Vec<_>>();
        retained_owners.sort_unstable();

        Ok(DisplayOwnerReconciliationPlan::new(
            candidates_to_admit,
            owners_to_teardown,
            retained_owners,
        ))
    }
}
