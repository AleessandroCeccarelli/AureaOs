// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only per-device DRM discovery composition.
//!
//! This module joins observations from the DRM inventory, EDID property,
//! canonical sysfs connector path and encoder routing. It does not choose a
//! CRTC, mutate KMS state, open devices or register logical outputs.

use aurea_desktop_api::display::DisplayIdentityEvidence;
use aurea_drm::{
    DrmConnectorId, DrmConnectorInterface, DrmConnectorStatus, DrmDeviceIdentity, DrmDisplayMode,
    DrmResourceSnapshot, EdidCapabilities, EdidIdentity,
};
use aurea_kms::{
    DrmConnectorEdidError, DrmConnectorRoutingObservation, DrmConnectorRoutingScanError,
    DrmConnectorSysfsError, DrmConnectorSysfsPath, DrmPlaneCapabilityScanError,
    DrmResourcePropertyCatalogError, DrmResourcePropertyCatalogs, DrmResourceScanError,
    DrmScanoutStateScanError, DrmScanoutStateSnapshot, DrmScanoutTopologyError,
    DrmScanoutTopologyManager, DrmScanoutTopologySnapshot, KmsConnectorRouteCandidate,
    LinuxDrmDevice, PlaneScanoutCapabilities, scan_connector_edid_observation,
    scan_connector_routing_with_crtcs, scan_connector_routing_with_resources,
    scan_connector_sysfs_path, scan_physical_scanout_state_for_handles,
    scan_plane_capabilities_for_handles_with_resources, scan_resource_property_catalogs,
    scan_resources_with_connector_handles,
};
use std::{
    os::fd::AsFd,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_DISCOVERY_REVISION: AtomicU64 = AtomicU64::new(1);

/// Connector-local observations collected during one device discovery pass.
///
/// An unavailable EDID, sysfs path or routing record is retained as an
/// explicit diagnostic. It does not turn a successfully enumerated DRM
/// resource scan into a fabricated identity or routing assignment.
#[derive(Debug)]
pub struct DisplayConnectorDiscovery {
    pub connector: DrmConnectorId,
    pub interface: DrmConnectorInterface,
    /// Kernel interface instance number; valid only within this discovery snapshot.
    pub interface_id: u32,
    pub status: DrmConnectorStatus,
    pub edid: Result<EdidIdentity, String>,
    /// Sink-declared EDID capabilities; not effective link or pipeline support.
    pub edid_capabilities: Result<EdidCapabilities, String>,
    pub sysfs_path: Result<DrmConnectorSysfsPath, String>,
    pub routing: Result<DrmConnectorRoutingObservation, String>,
}

impl DisplayConnectorDiscovery {
    /// Converts this connector's validated routing observation into a KMS
    /// allocation candidate. The mode and clone group are supplied by the
    /// caller's display policy; discovery never invents either decision.
    pub fn route_candidate(
        &self,
        mode: DrmDisplayMode,
        clone_group: Option<u64>,
    ) -> Option<KmsConnectorRouteCandidate> {
        if self.status != DrmConnectorStatus::Connected {
            return None;
        }
        let routing = self.routing.as_ref().ok()?;
        let mut current_crtcs = routing
            .encoders
            .iter()
            .filter_map(|encoder| encoder.current_crtc);
        let current_crtc = current_crtcs.next();
        if current_crtcs.any(|crtc| Some(crtc) != current_crtc) {
            return None;
        }
        Some(KmsConnectorRouteCandidate {
            connector: self.connector,
            encoders: routing.encoders.clone(),
            current_crtc,
            mode,
            clone_group,
        })
    }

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
    discovery_revision: u64,
    pub resources: DrmResourceSnapshot,
    pub connectors: Vec<DisplayConnectorDiscovery>,
    /// Plane formats, modifiers and CRTC masks scanned from this snapshot's exact handles.
    pub plane_capabilities: Vec<PlaneScanoutCapabilities>,
    /// Complete connector/CRTC/plane property catalogs from this exact resource scan.
    pub property_catalogs: DrmResourcePropertyCatalogs,
    /// Current connector/CRTC/plane state read through the exact handles used by this discovery pass.
    /// Failure remains explicit and does not erase the otherwise valid inventory.
    pub scanout_state: Result<DrmScanoutStateSnapshot, DrmScanoutStateScanError>,
    /// Strict connector/CRTC/plane correlation from the same captured handles and generation.
    pub scanout_topology: Result<DrmScanoutTopologySnapshot, DrmScanoutTopologyError>,
}

impl DisplayDeviceDiscoverySnapshot {
    /// Monotonic identity assigned only after a complete discovery pass.
    pub const fn discovery_revision(&self) -> u64 {
        self.discovery_revision
    }

    /// Returns the kernel resource-array index for this CRTC.
    ///
    /// Plane masks use this index, never the CRTC object ID. Indices outside
    /// the DRM 32-bit plane-mask range are rejected.
    pub fn crtc_resource_index(&self, crtc: aurea_drm::DrmCrtcId) -> Option<u32> {
        let index = self
            .resources
            .crtcs()
            .iter()
            .position(|candidate| *candidate == crtc)?;
        let index = u32::try_from(index).ok()?;
        (index < u32::BITS).then_some(index)
    }

    /// Returns the planes whose kernel CRTC mask includes this exact CRTC.
    ///
    /// An unknown CRTC or an index outside the mask width returns `None`;
    /// an empty vector means the CRTC exists but no discovered plane advertises
    /// compatibility with it. This does not select a plane, apply reservation
    /// policy, or establish GBM format/modifier compatibility.
    pub fn compatible_planes_for_crtc(
        &self,
        crtc: aurea_drm::DrmCrtcId,
    ) -> Option<Vec<&PlaneScanoutCapabilities>> {
        let crtc_index = self.crtc_resource_index(crtc)?;
        let crtc_bit = 1_u32 << crtc_index;
        Some(
            self.plane_capabilities
                .iter()
                .filter(|plane| plane.possible_crtcs_mask & crtc_bit != 0)
                .collect(),
        )
    }
}

/// A failure that prevents declaring the device inventory scan complete.
#[derive(Debug)]
pub enum DisplayDeviceDiscoveryError {
    ResourceScan(DrmResourceScanError),
    PlaneCapabilityScan(DrmPlaneCapabilityScanError),
    PropertyCatalogScan(DrmResourcePropertyCatalogError),
    ConnectorMissingFromSnapshot { connector: u32 },
    RevisionExhausted,
}

impl std::fmt::Display for DisplayDeviceDiscoveryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ResourceScan(error) => write!(f, "DRM inventory scan failed: {error}"),
            Self::PlaneCapabilityScan(error) => {
                write!(f, "DRM plane capability scan failed: {error}")
            }
            Self::PropertyCatalogScan(error) => {
                write!(f, "DRM property catalog scan failed: {error}")
            }
            Self::ConnectorMissingFromSnapshot { connector } => write!(
                f,
                "DRM connector {connector} handle is absent from its resource snapshot"
            ),
            Self::RevisionExhausted => f.write_str("Display discovery revision space is exhausted"),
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
    device_generation: u64,
) -> Result<DisplayDeviceDiscoverySnapshot, DisplayDeviceDiscoveryError> {
    let scan = scan_resources_with_connector_handles(device)
        .map_err(DisplayDeviceDiscoveryError::ResourceScan)?;

    let property_catalogs =
        scan_resource_property_catalogs(device, &scan.resource_handles, &scan.plane_handles)
            .map_err(DisplayDeviceDiscoveryError::PropertyCatalogScan)?;

    let plane_capabilities = scan_plane_capabilities_for_handles_with_resources(
        device,
        &scan.plane_handles,
        &scan.resource_handles,
    )
    .map_err(DisplayDeviceDiscoveryError::PlaneCapabilityScan)?;

    let scanout_state = scan_physical_scanout_state_for_handles(
        device,
        device_generation,
        &scan.resource_handles,
        &scan.plane_handles,
    );

    let scanout_topology = scanout_state
        .as_ref()
        .map_err(Clone::clone)
        .and_then(|state| {
            DrmScanoutTopologyManager.resolve(
                &scan.snapshot,
                state,
                &plane_capabilities,
                device.identity(),
                device_generation,
            )
        });

    let mut connectors = Vec::with_capacity(scan.connector_handles.len());
    for handle in &scan.connector_handles {
        let connector_id = DrmConnectorId::new(u32::from(*handle));
        let resource = scan
            .snapshot
            .connectors()
            .iter()
            .find(|item| item.connector() == connector_id)
            .ok_or(DisplayDeviceDiscoveryError::ConnectorMissingFromSnapshot {
                connector: connector_id.raw(),
            })?;
        let status = resource.status();
        let interface = resource.interface();
        let interface_id = resource.interface_id();

        let edid_observation = scan_connector_edid_observation(device, *handle)
            .map_err(|error: DrmConnectorEdidError| error.to_string());
        let (edid, edid_capabilities) = match edid_observation {
            Ok(observation) => (
                observation
                    .identity
                    .map_err(|error| format!("EDID identity: {error:?}")),
                observation
                    .capabilities
                    .map_err(|error| format!("EDID capabilities: {error:?}")),
            ),
            Err(error) => {
                let message = error.to_string();
                (Err(message.clone()), Err(message))
            }
        };
        let sysfs_path = scan_connector_sysfs_path(device.identity(), connector_id)
            .map_err(|error: DrmConnectorSysfsError| error.to_string());
        let routing =
            scan_connector_routing_with_resources(device, *handle, &scan.resource_handles)
                .map_err(|error: DrmConnectorRoutingScanError| error.to_string());

        connectors.push(DisplayConnectorDiscovery {
            connector: connector_id,
            interface,
            interface_id,
            status,
            edid,
            edid_capabilities,
            sysfs_path,
            routing,
        });
    }
    connectors.sort_by_key(|item| item.connector);
    let discovery_revision = NEXT_DISCOVERY_REVISION
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
            current.checked_add(1)
        })
        .map_err(|_| DisplayDeviceDiscoveryError::RevisionExhausted)?;

    Ok(DisplayDeviceDiscoverySnapshot {
        device: device.identity(),
        discovery_revision,
        resources: scan.snapshot,
        connectors,
        plane_capabilities,
        property_catalogs,
        scanout_state,
        scanout_topology,
    })
}
