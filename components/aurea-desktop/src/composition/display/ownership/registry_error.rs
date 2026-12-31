// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

/// Typed owner-registry insertion failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DisplayOwnerRegistryDuplicate {
    pub(crate) identity: DrmDeviceIdentity,
}
