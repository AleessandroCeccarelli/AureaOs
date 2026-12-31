// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

use super::entry::DisplayActiveOwnerEntry;

/// Complete, identity-unique active Display owner inventory for one worker pass.
pub(crate) struct DisplayActiveOwnerSet<'a> {
    pub(crate) entries: Vec<DisplayActiveOwnerEntry<'a>>,
}

impl<'a> DisplayActiveOwnerSet<'a> {
    pub(crate) fn identities(&self) -> Vec<DrmDeviceIdentity> {
        self.entries.iter().map(|entry| entry.identity).collect()
    }

    pub(crate) fn owners(&self) -> Vec<&'a super::super::owner::DisplayDeviceOwner> {
        self.entries.iter().map(|entry| entry.owner).collect()
    }

    pub(crate) fn owner_for(
        &self,
        identity: DrmDeviceIdentity,
    ) -> Option<&'a super::super::owner::DisplayDeviceOwner> {
        self.entries
            .iter()
            .find(|entry| entry.identity == identity)
            .map(|entry| entry.owner)
    }
}
