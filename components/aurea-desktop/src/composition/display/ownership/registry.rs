// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

use super::super::owner::DisplayDeviceOwner;

/// Worker-lifetime owner registry. It retains the concrete per-device owner,
/// including any pending teardown obligations, until shutdown succeeds.
pub(crate) struct DisplayDeviceOwnerRegistry {
    owners: Vec<DisplayDeviceOwner>,
}

impl DisplayDeviceOwnerRegistry {
    pub(crate) fn new() -> Self {
        Self { owners: Vec::new() }
    }

    /// Constructs the initial worker registry around its single already-admitted
    /// owner. No duplicate check is needed because the registry is new and empty.
    pub(crate) fn from_single_owner(owner: DisplayDeviceOwner) -> Self {
        Self {
            owners: vec![owner],
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.owners.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.owners.is_empty()
    }

    pub(crate) fn identities(&self) -> Vec<DrmDeviceIdentity> {
        let mut identities = self
            .owners
            .iter()
            .map(|owner| owner.identity())
            .collect::<Vec<_>>();
        identities.sort_unstable();
        identities
    }

    /// Returns identities in reverse admission order for dependency-safe teardown.
    pub(crate) fn shutdown_order(&self) -> Vec<DrmDeviceIdentity> {
        self.owners
            .iter()
            .rev()
            .map(|owner| owner.identity())
            .collect()
    }

    pub(crate) fn get(&self, identity: DrmDeviceIdentity) -> Option<&DisplayDeviceOwner> {
        self.owners
            .iter()
            .find(|owner| owner.identity() == identity)
    }

    pub(crate) fn get_mut(
        &mut self,
        identity: DrmDeviceIdentity,
    ) -> Option<&mut DisplayDeviceOwner> {
        self.owners
            .iter_mut()
            .find(|owner| owner.identity() == identity)
    }

    /// Rejects duplicate ownership while returning the original owner intact.
    pub(crate) fn insert(
        &mut self,
        owner: DisplayDeviceOwner,
    ) -> Result<
        (),
        (
            super::registry_error::DisplayOwnerRegistryDuplicate,
            DisplayDeviceOwner,
        ),
    > {
        if self.get(owner.identity()).is_some() {
            return Err((
                super::registry_error::DisplayOwnerRegistryDuplicate {
                    identity: owner.identity(),
                },
                owner,
            ));
        }
        // Preserve admission order: teardown must visit owners in reverse
        // order, while identity-based views sort their own copied snapshot.
        self.owners.push(owner);
        Ok(())
    }

    /// Removes an owner only after its caller has completed shutdown.
    pub(crate) fn remove_closed(
        &mut self,
        identity: DrmDeviceIdentity,
    ) -> Option<DisplayDeviceOwner> {
        let index = self
            .owners
            .iter()
            .position(|owner| owner.identity() == identity)?;
        Some(self.owners.remove(index))
    }

    pub(crate) fn owners(&self) -> &[DisplayDeviceOwner] {
        &self.owners
    }

    /// Checks exact identity membership without exposing mutable storage.
    pub(crate) fn contains(&self, identity: DrmDeviceIdentity) -> bool {
        self.owners.iter().any(|owner| owner.identity() == identity)
    }
}
