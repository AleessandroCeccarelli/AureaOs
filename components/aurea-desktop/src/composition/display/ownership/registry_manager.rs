// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

use super::registry::DisplayDeviceOwnerRegistry;
use super::registry_error::DisplayOwnerRegistryDuplicate;
use super::super::owner::DisplayDeviceOwner;

/// Coordinates owner retention. Removal is deliberately named as a post-close
/// operation so callers cannot confuse registry removal with shutdown itself.
pub(crate) struct DisplayOwnerRegistryManager;

impl DisplayOwnerRegistryManager {
    pub(crate) fn retain(
        registry: &mut DisplayDeviceOwnerRegistry,
        owner: DisplayDeviceOwner,
    ) -> Result<(), (DisplayOwnerRegistryDuplicate, DisplayDeviceOwner)> {
        registry.insert(owner)
    }

    pub(crate) fn release_closed(
        registry: &mut DisplayDeviceOwnerRegistry,
        identity: DrmDeviceIdentity,
    ) -> Option<DisplayDeviceOwner> {
        registry.remove_closed(identity)
    }

    pub(crate) fn active_identities(
        registry: &DisplayDeviceOwnerRegistry,
    ) -> Vec<DrmDeviceIdentity> {
        registry.identities()
    }
}
