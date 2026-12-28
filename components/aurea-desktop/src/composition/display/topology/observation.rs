// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed failures while preparing one device's topology observation.

use std::{error::Error, fmt, io};

use aurea_display::{DisplayDeviceDiscoverySnapshot, DisplayDeviceKmsAllocation};
use aurea_drm::DrmDeviceIdentity;

use super::{
    DisplayCapabilityProjectionError, DisplayConnectorCapabilitySnapshot,
    DisplayConnectorModeChoice, DisplayDeviceAllocationError, DisplayDeviceModeSelectionError,
};

#[derive(Debug)]
pub(crate) enum DisplayTopologyObservationError {
    RuntimeBorrowed,
    DeviceNotActive,
    MissingDrmDescriptor,
    Discovery { device: DrmDeviceIdentity, source: io::Error },
    SnapshotDeviceMismatch {
        expected: DrmDeviceIdentity,
        actual: DrmDeviceIdentity,
    },
    CapabilityProjection(DisplayCapabilityProjectionError),
    ModeSelection(DisplayDeviceModeSelectionError),
    Allocation(DisplayDeviceAllocationError),
}

impl fmt::Display for DisplayTopologyObservationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RuntimeBorrowed => f.write_str("Display runtime is already borrowed"),
            Self::DeviceNotActive => f.write_str("Display device is not active"),
            Self::MissingDrmDescriptor => f.write_str("Session-derived DRM descriptor is unavailable"),
            Self::Discovery { device, source } => write!(f, "DRM discovery failed for {device}: {source}"),
            Self::SnapshotDeviceMismatch { expected, actual } => {
                write!(f, "DRM snapshot identity mismatch: expected {expected}, got {actual}")
            }
            Self::CapabilityProjection(error) => write!(f, "capability projection failed: {error}"),
            Self::ModeSelection(error) => write!(f, "mode selection failed: {error}"),
            Self::Allocation(error) => write!(f, "route allocation failed: {error}"),
        }
    }
}

impl Error for DisplayTopologyObservationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Discovery { source, .. } => Some(source),
            Self::CapabilityProjection(error) => Some(error),
            Self::ModeSelection(error) => Some(error),
            Self::Allocation(error) => Some(error),
            _ => None,
        }
    }
}

pub(crate) struct PreparedTopologyObservation {
    pub(crate) snapshot: DisplayDeviceDiscoverySnapshot,
    pub(crate) allocation: DisplayDeviceKmsAllocation,
    pub(crate) mode_choices: Vec<DisplayConnectorModeChoice>,
    pub(crate) capabilities: Vec<DisplayConnectorCapabilitySnapshot>,
}
