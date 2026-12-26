// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable identity for one serialized device route transition.

use aurea_drm::DrmDeviceIdentity;

/// Identifies one transition within one incarnation of a DRM device.
///
/// The sequence is allocated by the owning device slot and is never reused
/// during that slot's lifetime. Device and device-generation identity are
/// captured at preparation and are not rewritten during later phases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DisplayTransitionIdentity {
    device: DrmDeviceIdentity,
    device_generation: u64,
    sequence: u64,
}

impl DisplayTransitionIdentity {
    pub(crate) const fn new(
        device: DrmDeviceIdentity,
        device_generation: u64,
        sequence: u64,
    ) -> Self {
        Self {
            device,
            device_generation,
            sequence,
        }
    }

    pub const fn device(self) -> DrmDeviceIdentity {
        self.device
    }
    pub const fn device_generation(self) -> u64 {
        self.device_generation
    }
    pub const fn sequence(self) -> u64 {
        self.sequence
    }
}
