// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable identity of one physical CRTC scanout group.

use aurea_drm::{DrmCrtcId, DrmDeviceIdentity};

/// Identifies a physical scanout group for one exact DRM device incarnation.
///
/// Unlike a transition identity, this key remains stable across topology
/// transitions while the admitted device generation remains active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DisplayScanoutGroupIdentity {
    device: DrmDeviceIdentity,
    device_generation: u64,
    crtc: DrmCrtcId,
}

impl DisplayScanoutGroupIdentity {
    pub fn new(
        device: DrmDeviceIdentity,
        device_generation: u64,
        crtc: DrmCrtcId,
    ) -> Result<Self, DisplayScanoutGroupIdentityError> {
        if device_generation == 0 {
            return Err(DisplayScanoutGroupIdentityError::InvalidDeviceGeneration);
        }
        Ok(Self {
            device,
            device_generation,
            crtc,
        })
    }

    pub const fn device(self) -> DrmDeviceIdentity {
        self.device
    }
    pub const fn device_generation(self) -> u64 {
        self.device_generation
    }
    pub const fn crtc(self) -> DrmCrtcId {
        self.crtc
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayScanoutGroupIdentityError {
    InvalidDeviceGeneration,
}

impl std::fmt::Display for DisplayScanoutGroupIdentityError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidDeviceGeneration => {
                formatter.write_str("scanout group device generation must be non-zero")
            }
        }
    }
}

impl std::error::Error for DisplayScanoutGroupIdentityError {}
