// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_display::DisplayDeviceState;
use aurea_drm::DrmDeviceIdentity;

use super::super::owner::DisplayDeviceOwner;
use super::batch::DisplayActiveOwnerSet;
use super::entry::DisplayActiveOwnerEntry;

#[derive(Debug)]
pub(crate) enum DisplayOwnerCollectionError {
    DuplicateOwner(DrmDeviceIdentity),
    InactiveOwner {
        identity: DrmDeviceIdentity,
        state: DisplayDeviceState,
    },
    OwnerStateUnavailable {
        identity: DrmDeviceIdentity,
        reason: String,
    },
}

/// Validates and orders borrowed per-device Display owners without taking ownership.
pub(crate) struct DisplayOwnerCollectionManager;

impl DisplayOwnerCollectionManager {
    pub(crate) fn collect<'a>(
        owners: &[&'a DisplayDeviceOwner],
    ) -> Result<DisplayActiveOwnerSet<'a>, DisplayOwnerCollectionError> {
        let mut entries = Vec::with_capacity(owners.len());
        for owner in owners {
            let identity = owner.identity();
            if entries
                .iter()
                .any(|entry: &DisplayActiveOwnerEntry<'_>| entry.identity == identity)
            {
                return Err(DisplayOwnerCollectionError::DuplicateOwner(identity));
            }

            let state = owner.state().map_err(|error| {
                DisplayOwnerCollectionError::OwnerStateUnavailable {
                    identity,
                    reason: error.to_string(),
                }
            })?;
            let DisplayDeviceState::Active { generation } = state else {
                return Err(DisplayOwnerCollectionError::InactiveOwner { identity, state });
            };
            entries.push(DisplayActiveOwnerEntry {
                identity,
                generation,
                owner,
            });
        }

        entries.sort_by_key(|entry| entry.identity);
        Ok(DisplayActiveOwnerSet { entries })
    }
}
