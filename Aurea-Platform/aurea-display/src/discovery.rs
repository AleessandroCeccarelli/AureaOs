// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only per-device DRM discovery composition.
//!
//! This module joins observations from the DRM inventory, EDID property,
//! canonical sysfs connector path and encoder routing. It does not choose a
//! CRTC, mutate KMS state, open devices or register logical outputs.

use std::os::fd::AsFd;
use aurea_desktop_api::display::DisplayIdentityEvidence;
use aurea_drm::{
    DrmConnectorId, DrmConnectorStatus, DrmDeviceIdentity, DrmResourceSnapshot,
    EdidIdentity,
};
use aurea_kms::{
    DrmConnectorRoutingObservation, DrmResourceScanError, DrmConnectorEdidError,
    DrmConnectorSysfsError, DrmConnectorSysfsPath, DrmConnectorRoutingScanError,
    LinuxDrmDevice, scan_connector_edid_identity, scan_connector_routing,
    scan_connector_sysfs_path, scan_resources,
};

/// Connector-local observations collected during one device discovery pass.
///
/// An unavailable EDID, sysfs path or routing record is retained as an
/// explicit diagnostic. It does not turn a successfully enumerated DRM
/// resource scan into a fabricated identity or routing assignment.
#[derive(Debug)]
pub struct DisplayConnectorDiscovery {
    pub connector: DrmConnectorId,
    pub status: DrmConnectorStatus,
    pub edid: Result<EdidIdentity, String>,
    pub sysfs_path: Result<DrmConnectorSysfsPath, String>,
    pub routing: Result<DrmConnectorRoutingObservation, String>,
}

impl DisplayConnectorDiscovery {
    /// Produces shared physical identity evidence only when both the EDID
    /// identity and canonical connector path were successfully observed.
    pub fn identity_evidence(&self) -> Option<DisplayIdentityEvidence> {
        let edid = self.edid.as_ref().ok()?;
        let path = self.sysfs_path.as_ref().ok()?;
        DisplayIdentityEvidence::new(
            path.canonical_path.to_string_lossy().into_owned(),
            edid.manufacturer(),
            edid.product_code(),
            edid.serial().map(str::to_owned),
        )
    }
}

/// Complete DRM inventory and connector enrichments for one active device.
#[derive(Debug)]
pub struct DisplayDeviceDiscoverySnapshot {
    pub device: DrmDeviceIdentity,
    pub resources: DrmResourceSnapshot,
    pub connectors: Vec<DisplayConnectorDiscovery>,
}

/// A failure that prevents declaring the device inventory scan complete.
#[derive(Debug)]
pub enum DisplayDeviceDiscoveryError {
    ResourceScan(DrmResourceScanError),
    ConnectorEnumeration(String),
    ConnectorInfo { connector: u32, message: String },
}

impl std::fmt::Display for DisplayDeviceDiscoveryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ResourceScan(error) => write!(f, "DRM inventory scan failed: {error}"),
            Self::ConnectorEnumeration(message) => write!(f, "DRM connector enumeration failed: {message}"),
            Self::ConnectorInfo { connector, message } => write!(f, "DRM connector {connector} state query failed: {message}"),
        }
    }
}
impl std::error::Error for DisplayDeviceDiscoveryError {}

/// Collects one read-only discovery snapshot from an already-open,
/// Session-owned DRM device descriptor.
///
/// Device inventory is captured once. Connector IDs are then enriched using
/// handles from that same resource enumeration, preventing accidental joins
/// against connector IDs from another DRM device. Per-connector enrichment
/// failures remain explicit in the returned snapshot.
pub fn discover_display_device<F: AsFd>(
    device: &LinuxDrmDevice<F>,
) -> Result<DisplayDeviceDiscoverySnapshot, DisplayDeviceDiscoveryError> {
    use drm::control::Device as ControlDevice;

    let resources = scan_resources(device)
        .map_err(DisplayDeviceDiscoveryError::ResourceScan)?;
    let handles = device.resource_handles()
        .map_err(|error| DisplayDeviceDiscoveryError::ConnectorEnumeration(error.to_string()))?;

    let mut connectors = Vec::with_capacity(handles.connectors().len());
    for handle in handles.connectors() {
        let connector_id = DrmConnectorId::new(u32::from(*handle));
        let info = device.get_connector(*handle, false)
            .map_err(|error| DisplayDeviceDiscoveryError::ConnectorInfo {
                connector: connector_id.raw(),
                message: error.to_string(),
            })?;
        let status = match info.state() {
            drm::control::connector::State::Connected => DrmConnectorStatus::Connected,
            drm::control::connector::State::Disconnected => DrmConnectorStatus::Disconnected,
            _ => DrmConnectorStatus::Unknown,
        };

        let edid = scan_connector_edid_identity(device, *handle)
            .map_err(|error: DrmConnectorEdidError| error.to_string());
        let sysfs_path = scan_connector_sysfs_path(device.identity(), connector_id)
            .map_err(|error: DrmConnectorSysfsError| error.to_string());
        let routing = scan_connector_routing(device, *handle)
            .map_err(|error: DrmConnectorRoutingScanError| error.to_string());

        connectors.push(DisplayConnectorDiscovery {
            connector: connector_id,
            status,
            edid,
            sysfs_path,
            routing,
        });
    }
    connectors.sort_by_key(|item| item.connector);

    Ok(DisplayDeviceDiscoverySnapshot {
        device: device.identity(),
        resources,
        connectors,
    })
}
