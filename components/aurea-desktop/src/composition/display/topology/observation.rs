// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed failures while preparing one device's topology observation.

use std::{error::Error, fmt, io};

use aurea_display::{
    DisplayDeviceDiscoverySnapshot, DisplayDeviceError, DisplayDeviceKmsAllocation,
    DisplayNativeRoutePreparationError, DisplayPreparedResourcesError,
    DisplayScanoutGroupTransitionError,
};
use aurea_drm::DrmDeviceIdentity;

use super::{
    DisplayCapabilityProjectionError, DisplayConnectorCapabilitySnapshot,
    DisplayConnectorModeChoice, DisplayDeviceAllocationError, DisplayDeviceModeSelectionError,
};

/// Failure while admitting a device-scoped immutable plan to its owner slot.
#[derive(Debug)]
pub(crate) enum DisplayTopologyAdmissionError {
    WrongDeviceScope {
        expected: DrmDeviceIdentity,
        actual: Option<DrmDeviceIdentity>,
    },
    RuntimeBorrowed,
    Runtime(DisplayDeviceError),
}

impl fmt::Display for DisplayTopologyAdmissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongDeviceScope { expected, actual } => {
                write!(
                    f,
                    "topology plan scope {actual:?} does not match Display owner {expected}"
                )
            }
            Self::RuntimeBorrowed => {
                f.write_str("Display runtime is already borrowed during transition admission")
            }
            Self::Runtime(error) => {
                write!(f, "Display runtime rejected topology transition: {error}")
            }
        }
    }
}

impl Error for DisplayTopologyAdmissionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Runtime(error) => Some(error),
            _ => None,
        }
    }
}

/// Failure while preparing one native route inside an admitted Planned transition.
#[derive(Debug)]
pub(crate) enum DisplayNativeResourcePreparationError {
    WrongDevice,
    SnapshotMismatch,
    StaleDeviceGeneration,
    RuntimeBorrowed,
    NoActiveTransition,
    StaleTransition,
    InvalidTransitionState,
    RouteNotInPlan,
    MissingDrmDescriptor,
    Native(DisplayNativeRoutePreparationError),
    PreparedSet(DisplayPreparedResourcesError),
    GroupTransitionPlanMismatch,
    ScanoutGroupRegistryUnavailable,
    ScanoutGroupTransition(DisplayScanoutGroupTransitionError),
    Runtime(DisplayDeviceError),
}

impl fmt::Display for DisplayNativeResourcePreparationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongDevice => f.write_str("route or snapshot belongs to another DRM device"),
            Self::SnapshotMismatch => {
                f.write_str("native mode selection does not belong to this discovery snapshot")
            }
            Self::StaleDeviceGeneration => {
                f.write_str("scanout request belongs to another active device generation")
            }
            Self::RuntimeBorrowed => {
                f.write_str("Display runtime is already borrowed during resource preparation")
            }
            Self::NoActiveTransition => {
                f.write_str("no active transition exists for native route preparation")
            }
            Self::StaleTransition => f.write_str("transition identity is stale"),
            Self::InvalidTransitionState => f.write_str(
                "native route resources can only be prepared while transition is Planned",
            ),
            Self::RouteNotInPlan => {
                f.write_str("route is not an addition or reconfiguration in the admitted plan")
            }
            Self::MissingDrmDescriptor => {
                f.write_str("Session-derived DRM descriptor is unavailable")
            }
            Self::Native(error) => write!(f, "native KMS route preparation failed: {error}"),
            Self::PreparedSet(error) => write!(
                f,
                "complete native transition resource set rejected: {error}"
            ),
            Self::GroupTransitionPlanMismatch => f.write_str(
                "prepared scanout-group transition does not match the admitted route plan",
            ),
            Self::ScanoutGroupRegistryUnavailable => {
                f.write_str("per-device scanout-group membership registry is unavailable")
            }
            Self::ScanoutGroupTransition(error) => {
                write!(f, "unable to derive scanout-group transition: {error}")
            }
            Self::Runtime(error) => write!(
                f,
                "Display runtime rejected prepared transition resources: {error}"
            ),
        }
    }
}

impl Error for DisplayNativeResourcePreparationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Native(error) => Some(error),
            Self::PreparedSet(error) => Some(error),
            Self::Runtime(error) => Some(error),
            Self::ScanoutGroupTransition(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub(crate) enum DisplayTopologyObservationError {
    RuntimeBorrowed,
    DeviceNotActive,
    StaleDeviceGeneration {
        expected: u64,
        actual: u64,
    },
    MissingDrmDescriptor,
    Discovery {
        device: DrmDeviceIdentity,
        source: io::Error,
    },
    SnapshotDeviceMismatch {
        expected: DrmDeviceIdentity,
        actual: DrmDeviceIdentity,
    },
    ScanoutStateUnavailable(String),
    ScanoutTopologyUnavailable(String),
    FramebufferOwnership(aurea_display::DisplayScanoutFramebufferObservationError),
    CapabilityProjection(DisplayCapabilityProjectionError),
    ModeSelection(DisplayDeviceModeSelectionError),
    Allocation(DisplayDeviceAllocationError),
}

impl fmt::Display for DisplayTopologyObservationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RuntimeBorrowed => f.write_str("Display runtime is already borrowed"),
            Self::DeviceNotActive => f.write_str("Display device is not active"),
            Self::StaleDeviceGeneration { expected, actual } => write!(
                f,
                "Display discovery snapshot generation {expected} is stale; active generation is {actual}"
            ),
            Self::MissingDrmDescriptor => {
                f.write_str("Session-derived DRM descriptor is unavailable")
            }
            Self::Discovery { device, source } => {
                write!(f, "DRM discovery failed for {device}: {source}")
            }
            Self::SnapshotDeviceMismatch { expected, actual } => {
                write!(
                    f,
                    "DRM snapshot identity mismatch: expected {expected}, got {actual}"
                )
            }
            Self::ScanoutStateUnavailable(error) => {
                write!(f, "physical scanout state is unavailable: {error}")
            }
            Self::ScanoutTopologyUnavailable(error) => {
                write!(f, "physical scanout topology is unavailable: {error}")
            }
            Self::FramebufferOwnership(error) => write!(
                f,
                "scanout framebuffer ownership correlation failed: {error}"
            ),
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
            Self::FramebufferOwnership(error) => Some(error),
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
