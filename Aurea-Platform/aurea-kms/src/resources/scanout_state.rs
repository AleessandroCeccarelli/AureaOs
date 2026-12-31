// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Descriptor-scoped observation of the physical DRM scanout state.

use drm::control::Device as ControlDevice;
use std::os::fd::AsFd;

use crate::LinuxDrmDevice;
use aurea_drm::DrmDeviceIdentity;

use super::properties::{DrmPropertyDescriptor, DrmPropertyScanError, scan_object_properties};

/// One connector's current CRTC binding and complete property snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmConnectorScanoutState {
    pub object_id: u32,
    pub crtc_id: u64,
    pub properties: Vec<DrmPropertyDescriptor>,
}

/// One CRTC's current mode/active values and complete property snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmCrtcScanoutState {
    pub object_id: u32,
    pub mode_blob_id: u64,
    pub active: u64,
    pub properties: Vec<DrmPropertyDescriptor>,
}

/// One plane's current framebuffer/CRTC bindings and complete property snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmPlaneScanoutState {
    pub object_id: u32,
    pub framebuffer_id: u64,
    pub crtc_id: u64,
    pub properties: Vec<DrmPropertyDescriptor>,
}

/// Complete physical scanout observation from one DRM descriptor incarnation.
///
/// This is a point-in-time read-only snapshot, not a reservation: the kernel
/// may change state after it is collected. Callers must revalidate generations
/// and rely on atomic TEST_ONLY plus commit-time kernel validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmScanoutStateSnapshot {
    pub(crate) device_identity: DrmDeviceIdentity,
    pub(crate) device_generation: u64,
    pub(crate) connectors: Vec<DrmConnectorScanoutState>,
    pub(crate) crtcs: Vec<DrmCrtcScanoutState>,
    pub(crate) planes: Vec<DrmPlaneScanoutState>,
}

impl DrmScanoutStateSnapshot {
    pub const fn device_identity(&self) -> DrmDeviceIdentity {
        self.device_identity
    }

    pub const fn device_generation(&self) -> u64 {
        self.device_generation
    }

    pub fn connectors(&self) -> &[DrmConnectorScanoutState] {
        &self.connectors
    }

    pub fn crtcs(&self) -> &[DrmCrtcScanoutState] {
        &self.crtcs
    }

    pub fn planes(&self) -> &[DrmPlaneScanoutState] {
        &self.planes
    }
}

/// Failure to obtain a complete physical scanout observation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrmScanoutStateScanError {
    Resources(String),
    ConnectorProperties(DrmPropertyScanError),
    CrtcProperties(DrmPropertyScanError),
    PlaneProperties(DrmPropertyScanError),
    MissingProperty { object_id: u32, name: &'static str },
    InvalidDeviceGeneration,
}

impl std::fmt::Display for DrmScanoutStateScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Resources(message) => {
                write!(f, "DRM scanout resource enumeration failed: {message}")
            }
            Self::ConnectorProperties(error) => write!(f, "{error}"),
            Self::CrtcProperties(error) => write!(f, "{error}"),
            Self::PlaneProperties(error) => write!(f, "{error}"),
            Self::InvalidDeviceGeneration => {
                f.write_str("DRM scanout snapshot requires a non-zero active device generation")
            }
            Self::MissingProperty { object_id, name } => {
                write!(f, "DRM object {object_id} has no {name} state property")
            }
        }
    }
}
impl std::error::Error for DrmScanoutStateScanError {}

fn required_value(
    object_id: u32,
    properties: &[DrmPropertyDescriptor],
    name: &'static str,
) -> Result<u64, DrmScanoutStateScanError> {
    let mut matches = properties.iter().filter(|property| property.name == name);
    let value = matches
        .next()
        .ok_or(DrmScanoutStateScanError::MissingProperty { object_id, name })?;
    if matches.next().is_some() {
        return Err(DrmScanoutStateScanError::Resources(format!(
            "DRM object {object_id} exposes duplicate {name} properties"
        )));
    }
    Ok(value.current_value)
}

/// Reads every connector, CRTC and plane state property from one device.
///
/// The scan is deliberately all-or-nothing. A missing required state property
/// or failed object query prevents callers from treating the inventory as a
/// complete detach plan. Property handles are not cached or retained here.
pub fn scan_physical_scanout_state<F: AsFd>(
    device: &LinuxDrmDevice<F>,
    device_generation: u64,
) -> Result<DrmScanoutStateSnapshot, DrmScanoutStateScanError> {
    if device_generation == 0 {
        return Err(DrmScanoutStateScanError::InvalidDeviceGeneration);
    }
    let resources = device
        .resource_handles()
        .map_err(|error| DrmScanoutStateScanError::Resources(error.to_string()))?;
    let plane_handles = device
        .plane_handles()
        .map_err(|error| DrmScanoutStateScanError::Resources(error.to_string()))?;
    scan_physical_scanout_state_for_handles(device, device_generation, &resources, &plane_handles)
}

/// Reads physical scanout properties using the exact resource and plane
/// handles captured by the caller. This allows discovery to keep inventory,
/// property catalogs and live scanout observations tied to one handle set.
pub fn scan_physical_scanout_state_for_handles<F: AsFd>(
    device: &LinuxDrmDevice<F>,
    device_generation: u64,
    resources: &drm::control::ResourceHandles,
    plane_handles: &[drm::control::plane::Handle],
) -> Result<DrmScanoutStateSnapshot, DrmScanoutStateScanError> {
    if device_generation == 0 {
        return Err(DrmScanoutStateScanError::InvalidDeviceGeneration);
    }

    let mut connectors = Vec::with_capacity(resources.connectors().len());
    for handle in resources.connectors() {
        let object_id = u32::from(*handle);
        let properties = scan_object_properties(device, *handle, object_id)
            .map_err(DrmScanoutStateScanError::ConnectorProperties)?;
        let crtc_id = required_value(object_id, &properties, "CRTC_ID")?;
        connectors.push(DrmConnectorScanoutState {
            object_id,
            crtc_id,
            properties,
        });
    }

    let mut crtcs = Vec::with_capacity(resources.crtcs().len());
    for handle in resources.crtcs() {
        let object_id = u32::from(*handle);
        let properties = scan_object_properties(device, *handle, object_id)
            .map_err(DrmScanoutStateScanError::CrtcProperties)?;
        let mode_blob_id = required_value(object_id, &properties, "MODE_ID")?;
        let active = required_value(object_id, &properties, "ACTIVE")?;
        crtcs.push(DrmCrtcScanoutState {
            object_id,
            mode_blob_id,
            active,
            properties,
        });
    }

    let mut planes = Vec::with_capacity(plane_handles.len());
    for handle in plane_handles.iter().copied() {
        let object_id = u32::from(handle);
        let properties = scan_object_properties(device, handle, object_id)
            .map_err(DrmScanoutStateScanError::PlaneProperties)?;
        let framebuffer_id = required_value(object_id, &properties, "FB_ID")?;
        let crtc_id = required_value(object_id, &properties, "CRTC_ID")?;
        planes.push(DrmPlaneScanoutState {
            object_id,
            framebuffer_id,
            crtc_id,
            properties,
        });
    }

    connectors.sort_by_key(|state| state.object_id);
    crtcs.sort_by_key(|state| state.object_id);
    planes.sort_by_key(|state| state.object_id);

    Ok(DrmScanoutStateSnapshot {
        device_identity: device.identity(),
        device_generation,
        connectors,
        crtcs,
        planes,
    })
}
