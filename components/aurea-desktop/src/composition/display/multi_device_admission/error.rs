// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

/// Errors raised while preparing an explicit multi-device admission plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DisplayMultiDeviceAdmissionError {
    DuplicateRequestedDevice(DrmDeviceIdentity),
    PrimaryRequestedAsSecondary(DrmDeviceIdentity),
    RequestedDeviceNotInInventory(DrmDeviceIdentity),
    PrimaryIdentityUnavailable(DrmDeviceIdentity),
    CandidateSeatMismatch {
        identity: DrmDeviceIdentity,
    },
}
