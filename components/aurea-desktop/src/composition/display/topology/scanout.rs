// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-route bridge from snapshot-bound KMS policy to owned scanout resources.

use std::{error::Error, fmt, os::fd::AsFd};

use super::observation::DisplayNativeResourcePreparationError;

use aurea_display::{
    DisplayBoundNativeMode, DisplayDeviceDiscoverySnapshot, DisplayDeviceKmsAllocation,
    DisplayPreparedKmsFramebuffer, DisplayTargetRoute,
};
use aurea_drm::{DrmConnectorStatus, DrmDeviceIdentity, DrmPlaneId};
use aurea_kms::{
    DrmPlaneType, GbmDeviceManager, GbmDeviceManagerError, KmsScanoutFramebufferAllocator,
    KmsScanoutFramebufferError, KmsScanoutLayout, KmsScanoutModifier, KmsScanoutUsage,
    LinuxDrmDevice, ScanoutFormat, select_scanout_plane,
};

/// Renderer/allocation-provider facts required to prepare one scanout buffer.
///
/// The provider must supply the format, usage and exact layout preference.
/// This adapter never guesses a preferred format or silently changes layouts.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DisplayScanoutRequest {
    pub(crate) format: u32,
    pub(crate) modifier: Option<u64>,
    pub(crate) usage: KmsScanoutUsage,
}

/// Why one route could not receive a snapshot-bound scanout framebuffer.
#[derive(Debug)]
pub(crate) enum DisplayScanoutPreparationError {
    WrongDevice {
        expected: DrmDeviceIdentity,
        actual: DrmDeviceIdentity,
    },
    StaleModeSelection,
    MissingRouteAssignment,
    DuplicateRouteAssignment,
    RouteAssignmentMismatch,
    MissingConnector,
    DisconnectedConnector,
    MissingConnectorResources,
    UnsupportedRouteMode,
    EncoderCrtcMismatch,
    MissingCrtcResourceIndex,
    NoCompatiblePlane,
    MissingSelectedPlane,
    Compatibility(GbmDeviceManagerError),
    Allocation(KmsScanoutFramebufferError),
    Owner(String),
}

impl fmt::Display for DisplayScanoutPreparationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongDevice { expected, actual } => {
                write!(
                    f,
                    "scanout device mismatch: expected {expected}, got {actual}"
                )
            }
            Self::StaleModeSelection => f.write_str(
                "scanout mode selection belongs to another device generation or discovery revision",
            ),
            Self::MissingRouteAssignment => {
                f.write_str("route has no successful KMS connector assignment")
            }
            Self::DuplicateRouteAssignment => {
                f.write_str("allocation contains duplicate assignments for this connector")
            }
            Self::RouteAssignmentMismatch => {
                f.write_str("route does not match the exact KMS connector assignment")
            }
            Self::MissingConnector => {
                f.write_str("route connector is absent from discovery snapshot")
            }
            Self::DisconnectedConnector => f.write_str("route connector is not connected"),
            Self::MissingConnectorResources => {
                f.write_str("route connector is absent from the DRM resource inventory")
            }
            Self::UnsupportedRouteMode => {
                f.write_str("route mode is absent from the connector's DRM mode inventory")
            }
            Self::EncoderCrtcMismatch => {
                f.write_str("selected encoder does not advertise the route's CRTC")
            }
            Self::MissingCrtcResourceIndex => {
                f.write_str("route CRTC has no valid index in this discovery snapshot")
            }
            Self::NoCompatiblePlane => f.write_str(
                "no unreserved primary plane supports the requested format/layout on this CRTC",
            ),
            Self::MissingSelectedPlane => {
                f.write_str("selected plane disappeared from the discovery snapshot")
            }
            Self::Compatibility(error) => write!(f, "KMS/GBM compatibility failed: {error}"),
            Self::Allocation(error) => write!(f, "scanout framebuffer allocation failed: {error}"),
            Self::Owner(message) => write!(f, "Display scanout owner unavailable: {message}"),
        }
    }
}

impl Error for DisplayScanoutPreparationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Compatibility(error) => Some(error),
            Self::Allocation(error) => Some(error),
            _ => None,
        }
    }
}

/// Validates the exact route provenance, selects a primary plane, intersects its
/// capabilities with GBM, and allocates an owned framebuffer.
///
/// The caller retains the active device owner and must separately bind the
/// returned guard to the admitted Display transition. No atomic request is
/// submitted here.
pub(crate) fn prepare_scanout_framebuffer<F: AsFd>(
    expected_generation: u64,
    snapshot: &DisplayDeviceDiscoverySnapshot,
    allocation: &DisplayDeviceKmsAllocation,
    drm: &LinuxDrmDevice<F>,
    gbm: &GbmDeviceManager,
    route: DisplayTargetRoute,
    selected_mode: DisplayBoundNativeMode,
    request: DisplayScanoutRequest,
    reserved_planes: &[DrmPlaneId],
) -> Result<DisplayPreparedKmsFramebuffer, DisplayScanoutPreparationError> {
    let identity = snapshot.device;
    if allocation.device != identity || drm.identity() != identity || route.device != identity {
        let actual = if allocation.device != identity {
            allocation.device
        } else if drm.identity() != identity {
            drm.identity()
        } else {
            route.device
        };
        return Err(DisplayScanoutPreparationError::WrongDevice {
            expected: identity,
            actual,
        });
    }

    if allocation.discovery_revision != snapshot.discovery_revision() {
        return Err(DisplayScanoutPreparationError::StaleModeSelection);
    }

    let catalog = selected_mode.catalog();
    if catalog.device() != identity
        || catalog.device_generation() != expected_generation
        || catalog.connector() != route.connector
        || catalog.discovery_revision() != snapshot.discovery_revision()
        || selected_mode.logical_mode().width() != route.mode.width()
        || selected_mode.logical_mode().height() != route.mode.height()
        || selected_mode.logical_mode().refresh_millihz() != route.mode.refresh_millihz()
        || selected_mode.native_timing()
            != route
                .mode
                .native_timing()
                .ok_or(DisplayScanoutPreparationError::StaleModeSelection)?
    {
        return Err(DisplayScanoutPreparationError::StaleModeSelection);
    }

    let mut matching_assignments = allocation
        .assignments
        .iter()
        .filter(|item| item.connector == route.connector);
    let assignment = matching_assignments
        .next()
        .ok_or(DisplayScanoutPreparationError::MissingRouteAssignment)?;
    if matching_assignments.next().is_some() {
        return Err(DisplayScanoutPreparationError::DuplicateRouteAssignment);
    }
    if assignment.encoder_id != Some(route.encoder_id)
        || assignment.crtc != Some(route.crtc)
        || assignment.mode != route.mode
        || assignment.clone_group != route.clone_group
    {
        return Err(DisplayScanoutPreparationError::RouteAssignmentMismatch);
    }

    let connector = snapshot
        .connectors
        .iter()
        .find(|item| item.connector == route.connector)
        .ok_or(DisplayScanoutPreparationError::MissingConnector)?;
    if connector.status != DrmConnectorStatus::Connected {
        return Err(DisplayScanoutPreparationError::DisconnectedConnector);
    }
    let routing = connector
        .routing
        .as_ref()
        .map_err(|_| DisplayScanoutPreparationError::EncoderCrtcMismatch)?;
    if !routing.encoders.iter().any(|encoder| {
        encoder.encoder_id == route.encoder_id && encoder.compatible_crtcs.contains(&route.crtc)
    }) {
        return Err(DisplayScanoutPreparationError::EncoderCrtcMismatch);
    }

    let connector_resources = snapshot
        .resources
        .connectors()
        .iter()
        .find(|item| item.connector() == route.connector)
        .ok_or(DisplayScanoutPreparationError::MissingConnectorResources)?;
    if !connector_resources.modes().contains(&route.mode) {
        return Err(DisplayScanoutPreparationError::UnsupportedRouteMode);
    }

    let crtc_index = snapshot
        .crtc_resource_index(route.crtc)
        .ok_or(DisplayScanoutPreparationError::MissingCrtcResourceIndex)?;
    let plane = select_scanout_plane(
        &snapshot.plane_capabilities,
        crtc_index,
        ScanoutFormat {
            format: request.format,
            modifier: request.modifier,
        },
        DrmPlaneType::Primary,
        reserved_planes,
    )
    .ok_or(DisplayScanoutPreparationError::NoCompatiblePlane)?;
    let plane_capabilities = snapshot
        .plane_capabilities
        .iter()
        .find(|candidate| candidate.plane_id == plane)
        .ok_or(DisplayScanoutPreparationError::MissingSelectedPlane)?;

    let compatibility = gbm
        .scanout_compatibility(
            identity,
            plane_capabilities,
            crtc_index,
            request.format,
            request.usage,
        )
        .map_err(DisplayScanoutPreparationError::Compatibility)?;

    let layout = match request.modifier {
        Some(raw) => KmsScanoutLayout::Modifier(KmsScanoutModifier::from(raw)),
        None => KmsScanoutLayout::Implicit,
    };
    let allocator = KmsScanoutFramebufferAllocator::new(identity, drm, gbm)
        .map_err(DisplayScanoutPreparationError::Allocation)?;
    let guard = allocator
        .allocate_owned_compatible(
            route.mode.width(),
            route.mode.height(),
            &compatibility,
            layout,
            request.usage,
        )
        .map_err(DisplayScanoutPreparationError::Allocation)?;

    Ok(DisplayPreparedKmsFramebuffer::new(plane, guard))
}

/// Failure while preparing one complete scanout-plus-native route resource.
#[derive(Debug)]
pub(crate) enum DisplayScanoutRoutePreparationError {
    Transition(DisplayNativeResourcePreparationError),
    Scanout(DisplayScanoutPreparationError),
}

impl fmt::Display for DisplayScanoutRoutePreparationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transition(error) => write!(f, "transition preflight failed: {error}"),
            Self::Scanout(error) => write!(f, "scanout preparation failed: {error}"),
        }
    }
}

impl Error for DisplayScanoutRoutePreparationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Transition(error) => Some(error),
            Self::Scanout(error) => Some(error),
        }
    }
}
