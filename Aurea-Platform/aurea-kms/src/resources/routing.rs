// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::{DrmConnectorId, DrmCrtcId};
use drm::control::Device as ControlDevice;
/// One encoder's routing capabilities for a connector in the current DRM snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmEncoderRoutingObservation {
    pub encoder_id: u32,
    pub compatible_crtcs: Vec<DrmCrtcId>,
    pub current_crtc: Option<DrmCrtcId>,
}

/// Routing observations for one connector, preserving every advertised encoder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmConnectorRoutingObservation {
    pub connector_id: DrmConnectorId,
    pub encoders: Vec<DrmEncoderRoutingObservation>,
}

/// Failure while reading connector-to-encoder-to-CRTC compatibility.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrmConnectorRoutingScanError {
    ResourceHandles(String),
    Connector {
        connector_id: u32,
        message: String,
    },
    Encoder {
        connector_id: u32,
        encoder_id: u32,
        message: String,
    },
    InvalidCrtcMask {
        connector_id: u32,
        encoder_id: u32,
        mask: u32,
        crtc_count: usize,
    },
    CrtcResourceOrderingMismatch {
        connector_id: u32,
        expected_count: usize,
        actual_count: usize,
    },
}

impl std::fmt::Display for DrmConnectorRoutingScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ResourceHandles(message) => {
                write!(f, "DRM routing resource query failed: {message}")
            }
            Self::Connector {
                connector_id,
                message,
            } => write!(
                f,
                "DRM connector {connector_id} routing query failed: {message}"
            ),
            Self::Encoder {
                connector_id,
                encoder_id,
                message,
            } => write!(
                f,
                "DRM connector {connector_id} encoder {encoder_id} query failed: {message}"
            ),
            Self::InvalidCrtcMask {
                connector_id,
                encoder_id,
                mask,
                crtc_count,
            } => write!(
                f,
                "DRM connector {connector_id} encoder {encoder_id} has CRTC mask {mask:#x} outside {crtc_count} resource entries"
            ),
            Self::CrtcResourceOrderingMismatch { connector_id, expected_count, actual_count } => write!(
                f,
                "DRM connector {connector_id} routing was given {expected_count} CRTC handles but the captured resource inventory contains {actual_count}"
            ),
        }
    }
}
impl std::error::Error for DrmConnectorRoutingScanError {}

/// Reads the connector's advertised encoders and resolves each encoder's
/// possible_crtcs bitmask against the CRTC ordering from the same resource scan.
///
/// DRM's mask indexes the resource array; it does not contain CRTC object IDs.
/// This function therefore returns typed CRTC IDs only after mapping each set
/// bit through that exact array. It performs no route selection or mutation.
pub fn scan_connector_routing<D: ControlDevice>(
    device: &D,
    connector: drm::control::connector::Handle,
) -> Result<DrmConnectorRoutingObservation, DrmConnectorRoutingScanError> {
    let resources = device
        .resource_handles()
        .map_err(|error| DrmConnectorRoutingScanError::ResourceHandles(error.to_string()))?;
    scan_connector_routing_with_resources(device, connector, &resources)
}

/// Scans encoder routing against the CRTC handle ordering captured by the
/// caller's resource snapshot, avoiding a second resource enumeration.
pub fn scan_connector_routing_with_crtcs<D: ControlDevice>(
    device: &D,
    connector: drm::control::connector::Handle,
    crtc_handles: &[drm::control::crtc::Handle],
) -> Result<DrmConnectorRoutingObservation, DrmConnectorRoutingScanError> {
    let resources = device
        .resource_handles()
        .map_err(|error| DrmConnectorRoutingScanError::ResourceHandles(error.to_string()))?;
    if resources.crtcs() != crtc_handles {
        return Err(DrmConnectorRoutingScanError::CrtcResourceOrderingMismatch {
            connector_id: u32::from(connector),
            expected_count: crtc_handles.len(),
            actual_count: resources.crtcs().len(),
        });
    }
    scan_connector_routing_with_resources(device, connector, &resources)
}

/// Resolves every encoder's CRTC mask against the exact resource handles
/// retained by the caller's discovery pass. The mask indexes this array;
/// it never contains CRTC object IDs.
pub fn scan_connector_routing_with_resources<D: ControlDevice>(
    device: &D,
    connector: drm::control::connector::Handle,
    resources: &drm::control::ResourceHandles,
) -> Result<DrmConnectorRoutingObservation, DrmConnectorRoutingScanError> {
    let connector_id = u32::from(connector);
    let connector_info = device.get_connector(connector, false).map_err(|error| {
        DrmConnectorRoutingScanError::Connector {
            connector_id,
            message: error.to_string(),
        }
    })?;

    let crtc_handles = resources.crtcs();
    if crtc_handles.len() > u32::BITS as usize {
        return Err(DrmConnectorRoutingScanError::InvalidCrtcMask {
            connector_id,
            encoder_id: 0,
            mask: 0,
            crtc_count: crtc_handles.len(),
        });
    }

    let mut encoders = Vec::with_capacity(connector_info.encoders().len());
    for encoder_handle in connector_info.encoders() {
        let encoder_id = u32::from(*encoder_handle);
        let info = device.get_encoder(*encoder_handle).map_err(|error| {
            DrmConnectorRoutingScanError::Encoder {
                connector_id,
                encoder_id,
                message: error.to_string(),
            }
        })?;
        let allowed_crtcs = resources.filter_crtcs(info.possible_crtcs());
        let compatible_crtcs = crtc_handles
            .iter()
            .filter(|handle| allowed_crtcs.contains(handle))
            .map(|handle| DrmCrtcId::new(u32::from(*handle)))
            .collect();
        let current_crtc = info.crtc().map(|handle| DrmCrtcId::new(u32::from(handle)));
        encoders.push(DrmEncoderRoutingObservation {
            encoder_id,
            compatible_crtcs,
            current_crtc,
        });
    }
    encoders.sort_by_key(|encoder| encoder.encoder_id);
    Ok(DrmConnectorRoutingObservation {
        connector_id: DrmConnectorId::new(connector_id),
        encoders,
    })
}
