// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

/// Rejected explicit GPU-role policy. No device has been opened on these paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DisplayGpuPolicyError {
    ZeroDeviceCapacity,
    CapacityExceeded { requested: usize, maximum: usize },
    DuplicateDevice(DrmDeviceIdentity),
    PrimaryAssignedAsSecondary(DrmDeviceIdentity),
    DeviceNotInInventory(DrmDeviceIdentity),
    CandidateSeatMismatch(DrmDeviceIdentity),
}
