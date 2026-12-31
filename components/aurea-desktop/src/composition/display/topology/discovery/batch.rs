// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Complete worker-wide set of immutable per-device discovery stages.

use std::{error::Error, fmt};

use aurea_drm::DrmDeviceIdentity;

use super::stage::DisplayDeviceDiscoveryStage;

/// Failure while capturing the complete active-device discovery set.
#[derive(Debug)]
pub(crate) enum DisplayDiscoveryBatchError {
    DuplicateActiveDevice(DrmDeviceIdentity),
    OwnerCollection(String),
    GenerationChanged {
        identity: DrmDeviceIdentity,
        expected: u64,
        actual: u64,
    },
    Device {
        identity: DrmDeviceIdentity,
        source: super::super::observation::DisplayTopologyObservationError,
    },
}

impl fmt::Display for DisplayDiscoveryBatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateActiveDevice(identity) => {
                write!(f, "Display owner {identity} was supplied more than once")
            }
            Self::OwnerCollection(reason) => {
                write!(f, "unable to collect active Display owners: {reason}")
            }
            Self::GenerationChanged { identity, expected, actual } => {
                write!(f, "Display owner {identity} changed generation during discovery (expected {expected}, observed {actual})")
            }
            Self::Device { identity, source } => {
                write!(f, "unable to capture discovery stage for {identity}: {source}")
            }
        }
    }
}

impl Error for DisplayDiscoveryBatchError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Device { source, .. } => Some(source),
            Self::DuplicateActiveDevice(_)
            | Self::OwnerCollection(_)
            | Self::GenerationChanged { .. } => None,
        }
    }
}

/// One stage per active DRM device, in deterministic device-identity order.
pub(crate) struct DisplayTopologyDiscoveryBatch {
    pub(crate) stages: Vec<(DrmDeviceIdentity, DisplayDeviceDiscoveryStage)>,
    pub(crate) active_devices: Vec<DrmDeviceIdentity>,
}

impl DisplayTopologyDiscoveryBatch {
    pub(crate) fn new(
        mut stages: Vec<(DrmDeviceIdentity, DisplayDeviceDiscoveryStage)>,
    ) -> Result<Self, DisplayDiscoveryBatchError> {
        stages.sort_by_key(|(identity, _)| *identity);
        for pair in stages.windows(2) {
            if pair[0].0 == pair[1].0 {
                return Err(DisplayDiscoveryBatchError::DuplicateActiveDevice(pair[0].0));
            }
        }
        let active_devices = stages.iter().map(|(identity, _)| *identity).collect();
        Ok(Self {
            stages,
            active_devices,
        })
    }
}
