// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

use super::registry::DisplayDeviceOwnerRegistry;
use super::manager::{DisplayOwnerCollectionError, DisplayOwnerCollectionManager};
use super::batch::DisplayActiveOwnerSet;
use super::registry_error::DisplayOwnerRegistryDuplicate;
use super::super::owner::DisplayDeviceOwner;
use super::super::super::session::SessionOwner;
use aurea_compositor::service::CompositorSourceControl;
use std::io;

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

    /// Captures a validated active-owner view without transferring ownership.
    pub(crate) fn collect_active<'a>(
        registry: &'a DisplayDeviceOwnerRegistry,
    ) -> Result<DisplayActiveOwnerSet<'a>, DisplayOwnerCollectionError> {
        let owners = registry.owners().iter().collect::<Vec<_>>();
        DisplayOwnerCollectionManager::collect(&owners)
    }

    /// Returns reverse admission order, not identity sort order.
    pub(crate) fn shutdown_order(
        registry: &DisplayDeviceOwnerRegistry,
    ) -> Vec<DrmDeviceIdentity> {
        registry.shutdown_order()
    }

    /// Borrows all retained owners for APIs that require an explicit owner
    /// slice. The returned references preserve admission order.
    pub(crate) fn owner_refs<'a>(
        registry: &'a DisplayDeviceOwnerRegistry,
    ) -> Vec<&'a DisplayDeviceOwner> {
        registry.owners().iter().collect()
    }

    /// Attempts shutdown in reverse admission order after the caller has
    /// retired every published scanout owned by these devices. This method
    /// does not disable outputs or mutate the global output registry. Owners
    /// are removed only after individual shutdown succeeds; failures remain
    /// in the registry for a later recovery attempt.
    pub(crate) fn shutdown_all_after_scanout_retirement<State: 'static>(
        registry: &mut DisplayDeviceOwnerRegistry,
        control: &CompositorSourceControl<State>,
        session: &SessionOwner,
    ) -> Vec<(DrmDeviceIdentity, String)> {
        let order = registry.shutdown_order();
        let mut failures = Vec::new();

        for identity in order {
            let Some(owner) = registry.get_mut(identity) else {
                failures.push((identity, "owner disappeared during shutdown".to_owned()));
                continue;
            };
            if let Err(error) = owner.shutdown(control, session) {
                failures.push((identity, error.to_string()));
                continue;
            }
            let _ = registry.remove_closed(identity);
        }

        failures
    }

    /// Reports whether every retained owner has completed teardown.
    pub(crate) fn shutdown_complete(registry: &DisplayDeviceOwnerRegistry) -> bool {
        registry.is_empty()
    }

    /// Resolves an exact owner reference without creating a second owner.
    pub(crate) fn require_owner<'a>(
        registry: &'a DisplayDeviceOwnerRegistry,
        identity: DrmDeviceIdentity,
    ) -> io::Result<&'a DisplayDeviceOwner> {
        registry.get(identity).ok_or_else(|| {
            io::Error::other(format!("Display owner {identity} is not registered"))
        })
    }

    pub(crate) fn active_identities(
        registry: &DisplayDeviceOwnerRegistry,
    ) -> Vec<DrmDeviceIdentity> {
        registry.identities()
    }
}
