// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::{
    DrmConnectorId, DrmConnectorInterface, DrmConnectorResources, DrmConnectorStatus, DrmCrtcId,
    DrmDisplayMode,
    DrmNativeModeTiming, DrmPlaneId, DrmResourceSnapshot,
};
use drm::control::{self, Device as ControlDevice, Mode, ModeFlags};
/// Errors returned while reading a kernel DRM resource snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrmResourceScanError {
    ResourceHandles(String),
    PlaneHandles(String),
    Connector { connector_id: u32, message: String },
    Encoder { connector_id: u32, message: String },
    Crtc { connector_id: u32, message: String },
}

impl std::fmt::Display for DrmResourceScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ResourceHandles(message) => write!(f, "DRM resource query failed: {message}"),
            Self::PlaneHandles(message) => write!(f, "DRM plane query failed: {message}"),
            Self::Connector {
                connector_id,
                message,
            } => write!(f, "DRM connector {connector_id} query failed: {message}"),
            Self::Encoder {
                connector_id,
                message,
            } => write!(
                f,
                "DRM connector {connector_id} encoder query failed: {message}"
            ),
            Self::Crtc {
                connector_id,
                message,
            } => write!(
                f,
                "DRM connector {connector_id} CRTC query failed: {message}"
            ),
        }
    }
}
impl std::error::Error for DrmResourceScanError {}

fn connector_interface(interface: control::connector::Interface) -> DrmConnectorInterface {
    use control::connector::Interface as Native;

    match interface {
        Native::Unknown => DrmConnectorInterface::Unknown,
        Native::VGA => DrmConnectorInterface::Vga,
        Native::DVII => DrmConnectorInterface::DviI,
        Native::DVID => DrmConnectorInterface::DviD,
        Native::DVIA => DrmConnectorInterface::DviA,
        Native::Composite => DrmConnectorInterface::Composite,
        Native::SVideo => DrmConnectorInterface::SVideo,
        Native::LVDS => DrmConnectorInterface::Lvds,
        Native::Component => DrmConnectorInterface::Component,
        Native::NinePinDIN => DrmConnectorInterface::NinePinDin,
        Native::DisplayPort => DrmConnectorInterface::DisplayPort,
        Native::HDMIA => DrmConnectorInterface::HdmiA,
        Native::HDMIB => DrmConnectorInterface::HdmiB,
        Native::TV => DrmConnectorInterface::Tv,
        Native::EmbeddedDisplayPort => DrmConnectorInterface::EmbeddedDisplayPort,
        Native::Virtual => DrmConnectorInterface::Virtual,
        Native::DSI => DrmConnectorInterface::Dsi,
        Native::DPI => DrmConnectorInterface::Dpi,
        Native::Writeback => DrmConnectorInterface::Writeback,
        Native::SPI => DrmConnectorInterface::Spi,
        Native::USB => DrmConnectorInterface::Usb,
        _ => DrmConnectorInterface::Other,
    }
}

fn refresh_millihz(mode: Mode) -> u32 {
    let (_, _, horizontal_total) = mode.hsync();
    let (_, _, vertical_total) = mode.vsync();
    if horizontal_total == 0 || vertical_total == 0 {
        return 0;
    }
    let mut numerator = u64::from(mode.clock()) * 1_000_000;
    let mut denominator = u64::from(horizontal_total) * u64::from(vertical_total);
    let flags = mode.flags();
    if flags.contains(ModeFlags::INTERLACE) {
        numerator = numerator.saturating_mul(2);
    }
    if flags.contains(ModeFlags::DBLSCAN) {
        denominator = denominator.saturating_mul(2);
    }
    denominator = denominator.saturating_mul(u64::from(mode.vscan().max(1)));
    u32::try_from(numerator.saturating_add(denominator / 2) / denominator).unwrap_or(u32::MAX)
}

fn convert_mode(mode: Mode) -> Option<DrmDisplayMode> {
    let (horizontal_sync_start, horizontal_sync_end, horizontal_total) = mode.hsync();
    let (vertical_sync_start, vertical_sync_end, vertical_total) = mode.vsync();
    let (width, height) = mode.size();
    let native = DrmNativeModeTiming::new(
        mode.clock(),
        width,
        horizontal_sync_start,
        horizontal_sync_end,
        horizontal_total,
        mode.hskew(),
        height,
        vertical_sync_start,
        vertical_sync_end,
        vertical_total,
        mode.vscan(),
        mode.vrefresh(),
        mode.flags().bits(),
        mode.mode_type().bits(),
    );
    DrmDisplayMode::with_native_timing(refresh_millihz(mode), native)
}

/// Reads connectors, CRTCs and planes directly through drm-rs.
///
/// This scan is observational: it never changes connector state, performs a
/// modeset, takes DRM master or submits a frame. Forced probing is deliberately
/// disabled because it can block; it belongs to a separate explicit operation.
/// One resource snapshot and the connector handles from the exact same
/// kernel resource enumeration.
#[derive(Debug)]
pub struct DrmResourceScan {
    /// Exact kernel resource-handle ordering used to interpret all CRTC masks.
    pub resource_handles: drm::control::ResourceHandles,
    pub snapshot: DrmResourceSnapshot,
    pub connector_handles: Vec<drm::control::connector::Handle>,
    pub crtc_handles: Vec<drm::control::crtc::Handle>,
    pub plane_handles: Vec<drm::control::plane::Handle>,
}

/// Scans DRM resources once and preserves connector handles from that scan.
pub fn scan_resources_with_connector_handles<D: ControlDevice>(
    device: &D,
) -> Result<DrmResourceScan, DrmResourceScanError> {
    let resources = device
        .resource_handles()
        .map_err(|error| DrmResourceScanError::ResourceHandles(error.to_string()))?;
    let plane_handles = device
        .plane_handles()
        .map_err(|error| DrmResourceScanError::PlaneHandles(error.to_string()))?;

    let mut connectors = Vec::with_capacity(resources.connectors().len());
    for handle in resources.connectors() {
        let connector_id = u32::from(*handle);
        let info = device.get_connector(*handle, false).map_err(|error| {
            DrmResourceScanError::Connector {
                connector_id,
                message: error.to_string(),
            }
        })?;
        let status = match info.state() {
            control::connector::State::Connected => DrmConnectorStatus::Connected,
            control::connector::State::Disconnected => DrmConnectorStatus::Disconnected,
            _ => DrmConnectorStatus::Unknown,
        };
        let current_mode = info
            .current_encoder()
            .map(|encoder_handle| {
                device
                    .get_encoder(encoder_handle)
                    .map_err(|error| DrmResourceScanError::Encoder {
                        connector_id,
                        message: error.to_string(),
                    })
            })
            .transpose()?
            .and_then(|encoder| encoder.crtc())
            .map(|crtc_handle| {
                device
                    .get_crtc(crtc_handle)
                    .map_err(|error| DrmResourceScanError::Crtc {
                        connector_id,
                        message: error.to_string(),
                    })
            })
            .transpose()?
            .and_then(|crtc| crtc.mode())
            .and_then(convert_mode);
        let modes = info
            .modes()
            .iter()
            .copied()
            .filter_map(convert_mode)
            .collect();
        let encoders = info
            .encoders()
            .iter()
            .map(|encoder| u32::from(*encoder))
            .collect();
        connectors.push(DrmConnectorResources::new(
            DrmConnectorId::new(connector_id),
            connector_interface(info.interface()),
            info.interface_id(),
            status,
            encoders,
            modes,
            current_mode,
        ));
    }
    let crtcs = resources
        .crtcs()
        .iter()
        .map(|handle| DrmCrtcId::new(u32::from(*handle)))
        .collect();
    let planes = plane_handles
        .iter()
        .copied()
        .map(|handle| DrmPlaneId::new(u32::from(handle)))
        .collect();
    let connector_handles = resources.connectors().to_vec();
    let crtc_handles = resources.crtcs().to_vec();
    Ok(DrmResourceScan {
        resource_handles: resources,
        snapshot: DrmResourceSnapshot::new(connectors, crtcs, planes),
        connector_handles,
        crtc_handles,
        plane_handles,
    })
}

/// Reads the current DRM resource inventory.
pub fn scan_resources<D: ControlDevice>(
    device: &D,
) -> Result<DrmResourceSnapshot, DrmResourceScanError> {
    scan_resources_with_connector_handles(device).map(|scan| scan.snapshot)
}
