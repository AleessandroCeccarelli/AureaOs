// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

use super::super::owner::DisplayDeviceOwner;

/// One borrowed, active Display owner and the generation observed during collection.
pub(crate) struct DisplayActiveOwnerEntry<'a> {
    pub(crate) identity: DrmDeviceIdentity,
    pub(crate) generation: u64,
    pub(crate) owner: &'a DisplayDeviceOwner,
}
