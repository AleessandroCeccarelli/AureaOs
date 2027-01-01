// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Snapshot-bound projection of verified connector mode capabilities.

use std::{error::Error, fmt};

use aurea_desktop_api::display::{
    DisplayCapabilities, DisplayChromaticity, DisplayConnector, DisplayId, DisplayIdentityEvidence,
    DisplayMode, DisplayPhysicalSize, DisplaySinkChromaticities,
};
use aurea_display::DisplayDeviceDiscoverySnapshot;
use aurea_drm::{
    DrmConnectorId, DrmConnectorInterface, DrmConnectorStatus, DrmDeviceIdentity, DrmDisplayMode,
    EdidCapabilities,
};

/// Hardware facts observed for one connector in one discovery revision.
///
/// This deliberately is not a user-facing `DisplayDescriptor`: stable output
/// IDs, connector naming/type, and effective VRR/HDR capabilities belong to
/// their authoritative providers and are not fabricated from a DRM object ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DisplayConnectorCapabilitySnapshot {
    pub(crate) device: DrmDeviceIdentity,
    pub(crate) connector: DrmConnectorId,
    pub(crate) discovery_revision: u64,
    pub(crate) status: DrmConnectorStatus,
    /// Kernel connector category retained as snapshot metadata, not a persistent identity.
    pub(crate) interface: DrmConnectorInterface,
    /// Public connector category, conservatively mapped from the DRM interface.
    pub(crate) connector_type: DisplayConnector,
    /// Canonical kernel connector label, when sysfs supplied a valid path.
    /// This is a technical connector label, not a physical monitor identity.
    pub(crate) connector_name: Option<String>,
    /// Sink-declared EDID data; never treated as effective link/pipeline capability.
    pub(crate) edid_capabilities: Result<EdidCapabilities, String>,
    /// Safe projection of EDID declarations; effective VRR/HDR remain unknown.
    pub(crate) sink_capabilities: DisplayCapabilities,
    /// Registry identity for an already-published output; None for new/unpublished connectors.
    pub(crate) published_output: Option<(DisplayId, u64)>,
    pub(crate) supported_modes: Vec<DisplayMode>,
    pub(crate) current_mode: Option<DisplayMode>,
    pub(crate) identity_evidence: Option<DisplayIdentityEvidence>,
}

/// A connector mode could not be represented without losing native provenance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayCapabilityProjectionError {
    MissingResourceConnector(DrmConnectorId),
    CurrentModeNotAdvertised {
        connector: DrmConnectorId,
    },
    MissingNativeTiming {
        connector: DrmConnectorId,
        mode_index: usize,
    },
    InvalidLogicalMode {
        connector: DrmConnectorId,
        mode_index: usize,
    },
}

impl fmt::Display for DisplayCapabilityProjectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingResourceConnector(connector) => write!(
                f,
                "connector {} is absent from the resource snapshot",
                connector.raw()
            ),
            Self::CurrentModeNotAdvertised { connector } => write!(
                f,
                "connector {} current mode is absent from its advertised mode list",
                connector.raw()
            ),
            Self::MissingNativeTiming {
                connector,
                mode_index,
            } => write!(
                f,
                "connector {} mode {mode_index} has no native timing",
                connector.raw()
            ),
            Self::InvalidLogicalMode {
                connector,
                mode_index,
            } => write!(
                f,
                "connector {} mode {mode_index} has invalid logical values",
                connector.raw()
            ),
        }
    }
}

impl Error for DisplayCapabilityProjectionError {}

fn logical_mode(
    connector: DrmConnectorId,
    mode_index: usize,
    mode: DrmDisplayMode,
) -> Result<DisplayMode, DisplayCapabilityProjectionError> {
    if mode.native_timing().is_none() {
        return Err(DisplayCapabilityProjectionError::MissingNativeTiming {
            connector,
            mode_index,
        });
    }
    DisplayMode::new(mode.width(), mode.height(), mode.refresh_millihz()).ok_or(
        DisplayCapabilityProjectionError::InvalidLogicalMode {
            connector,
            mode_index,
        },
    )
}

/// Maps only connector categories with an unambiguous public equivalent.
/// Generic USB and vendor/legacy interfaces remain Unknown rather than being
/// mislabeled as USB-C or another physical connector.
fn public_connector_type(interface: DrmConnectorInterface) -> DisplayConnector {
    match interface {
        DrmConnectorInterface::Vga => DisplayConnector::Vga,
        DrmConnectorInterface::DviI | DrmConnectorInterface::DviD | DrmConnectorInterface::DviA => {
            DisplayConnector::Dvi
        }
        DrmConnectorInterface::DisplayPort => DisplayConnector::DisplayPort,
        DrmConnectorInterface::EmbeddedDisplayPort => DisplayConnector::EmbeddedDisplayPort,
        DrmConnectorInterface::HdmiA | DrmConnectorInterface::HdmiB => DisplayConnector::Hdmi,
        DrmConnectorInterface::Virtual => DisplayConnector::Virtual,
        DrmConnectorInterface::Unknown
        | DrmConnectorInterface::Composite
        | DrmConnectorInterface::SVideo
        | DrmConnectorInterface::Lvds
        | DrmConnectorInterface::Component
        | DrmConnectorInterface::NinePinDin
        | DrmConnectorInterface::Tv
        | DrmConnectorInterface::Dsi
        | DrmConnectorInterface::Dpi
        | DrmConnectorInterface::Writeback
        | DrmConnectorInterface::Spi
        | DrmConnectorInterface::Usb
        | DrmConnectorInterface::Other => DisplayConnector::Unknown,
    }
}

/// Projects only facts present in the exact discovery snapshot.
///
/// Native timing is required for every advertised mode so downstream policy
/// can bind a logical choice back to the same snapshot without guessing.
pub(crate) fn project_connector_capabilities(
    snapshot: &DisplayDeviceDiscoverySnapshot,
) -> Result<Vec<DisplayConnectorCapabilitySnapshot>, DisplayCapabilityProjectionError> {
    let mut projected = Vec::with_capacity(snapshot.connectors.len());

    for discovery in &snapshot.connectors {
        let resources = snapshot
            .resources
            .connectors()
            .iter()
            .find(|item| item.connector() == discovery.connector)
            .ok_or(DisplayCapabilityProjectionError::MissingResourceConnector(
                discovery.connector,
            ))?;

        let mut supported_modes = Vec::new();
        let mut current_mode = None;

        supported_modes.reserve(resources.modes().len());
        for (index, mode) in resources.modes().iter().copied().enumerate() {
            supported_modes.push(logical_mode(discovery.connector, index, mode)?);
        }

        if let Some(mode) = resources.current_mode() {
            let index = resources
                .modes()
                .iter()
                .position(|candidate| *candidate == mode)
                .ok_or(DisplayCapabilityProjectionError::CurrentModeNotAdvertised {
                    connector: discovery.connector,
                })?;
            current_mode = Some(logical_mode(discovery.connector, index, mode)?);
        }

        let connector_name = discovery
            .sysfs_path
            .as_ref()
            .ok()
            .and_then(|path| path.canonical_path.file_name())
            .and_then(|name| name.to_str())
            .map(str::to_owned);

        let mut sink_capabilities = DisplayCapabilities::default();
        if let Ok(edid) = &discovery.edid_capabilities {
            sink_capabilities.physical_size =
                edid.physical_size_mm
                    .map(|(width_mm, height_mm)| DisplayPhysicalSize {
                        width_mm: u32::from(width_mm),
                        height_mm: u32::from(height_mm),
                    });
            sink_capabilities.maximum_bits_per_color = edid.maximum_bits_per_color;
            sink_capabilities.sink_chromaticities = edid.chromaticity.map(|value| {
                let coordinate = |(x_1024, y_1024)| DisplayChromaticity { x_1024, y_1024 };
                DisplaySinkChromaticities {
                    red: coordinate(value.red),
                    green: coordinate(value.green),
                    blue: coordinate(value.blue),
                    white: coordinate(value.white),
                }
            });
        }

        projected.push(DisplayConnectorCapabilitySnapshot {
            device: snapshot.device,
            connector: discovery.connector,
            discovery_revision: snapshot.discovery_revision(),
            status: discovery.status,
            interface: discovery.interface,
            connector_type: public_connector_type(discovery.interface),
            connector_name,
            edid_capabilities: discovery.edid_capabilities.clone(),
            sink_capabilities,
            published_output: None,
            supported_modes,
            current_mode,
            identity_evidence: discovery.identity_evidence(),
        });
    }

    Ok(projected)
}
