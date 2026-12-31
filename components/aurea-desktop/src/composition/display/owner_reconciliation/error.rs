// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

/// Validation failures while reconciling desired devices with retained owners.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DisplayOwnerReconciliationError {
    DuplicateRequestedDevice(DrmDeviceIdentity),
    RequestedDeviceNotInInventory(DrmDeviceIdentity),
    InventorySeatMismatch,
}
