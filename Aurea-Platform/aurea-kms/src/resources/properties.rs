// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::{EdidIdentity, EdidIdentityError, parse_edid_identity};
use drm::control::Device as ControlDevice;
/// Failure while obtaining validated identity from one connector's EDID blob.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrmConnectorEdidError {
    PropertyScan(DrmPropertyScanError),
    MissingProperty,
    InvalidBlobId,
    BlobRead(String),
    InvalidEdid(EdidIdentityError),
}

impl std::fmt::Display for DrmConnectorEdidError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PropertyScan(error) => write!(f, "{error}"),
            Self::MissingProperty => f.write_str("DRM connector does not expose EDID"),
            Self::InvalidBlobId => {
                f.write_str("DRM connector EDID property contains an invalid blob ID")
            }
            Self::BlobRead(message) => write!(f, "DRM connector EDID blob read failed: {message}"),
            Self::InvalidEdid(error) => write!(f, "DRM connector EDID is invalid: {error:?}"),
        }
    }
}
impl std::error::Error for DrmConnectorEdidError {}

/// Reads and validates the EDID identity blob for one connector.
///
/// The connector path is intentionally not synthesized here: it is a separate
/// sysfs observation and must be joined by the caller using this connector ID.
pub fn scan_connector_edid_identity<D: ControlDevice>(
    device: &D,
    connector: drm::control::connector::Handle,
) -> Result<EdidIdentity, DrmConnectorEdidError> {
    let connector_id = u32::from(connector);
    let properties = scan_object_properties(device, connector, connector_id)
        .map_err(DrmConnectorEdidError::PropertyScan)?;
    let property = properties
        .iter()
        .find(|property| property.name == "EDID")
        .ok_or(DrmConnectorEdidError::MissingProperty)?;
    if property.id == 0 || property.current_value == 0 {
        return Err(DrmConnectorEdidError::InvalidBlobId);
    }
    let bytes = device
        .get_property_blob(property.current_value)
        .map_err(|error| DrmConnectorEdidError::BlobRead(error.to_string()))?;
    parse_edid_identity(&bytes).map_err(DrmConnectorEdidError::InvalidEdid)
}

/// DRM object class whose properties are being inspected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrmObjectKind {
    Connector,
    Crtc,
    Plane,
}

/// One property exposed by a DRM object.
///
/// Property names and numeric identifiers are kernel ABI observations. The
/// runtime resolves required names per object instead of assuming identifiers
/// are stable between drivers or device instances.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmPropertyDescriptor {
    pub id: u32,
    pub name: String,
    pub current_value: u64,
    pub mutable: bool,
    pub atomic: bool,
}

/// Errors returned while inspecting an object's property catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmPropertyScanError {
    pub object_id: u32,
    pub message: String,
}

impl std::fmt::Display for DrmPropertyScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "DRM object {} property scan failed: {}",
            self.object_id, self.message
        )
    }
}
impl std::error::Error for DrmPropertyScanError {}

/// Reads the current property catalog for a connector, CRTC or plane.
///
/// The result is deliberately data-only. It does not cache handles across
/// device reactivation and does not issue any property mutation.
pub fn scan_object_properties<D, H>(
    device: &D,
    object: H,
    object_id: u32,
) -> Result<Vec<DrmPropertyDescriptor>, DrmPropertyScanError>
where
    D: ControlDevice,
    H: drm::control::ResourceHandle + Copy,
{
    let values = device
        .get_properties(object)
        .map_err(|error| DrmPropertyScanError {
            object_id,
            message: error.to_string(),
        })?;
    let mut descriptors = Vec::with_capacity(values.iter().count());
    for (property_handle, current_value) in values.iter() {
        let info = device
            .get_property(*property_handle)
            .map_err(|error| DrmPropertyScanError {
                object_id,
                message: error.to_string(),
            })?;
        descriptors.push(DrmPropertyDescriptor {
            id: u32::from(*property_handle),
            name: info.name().to_string_lossy().into_owned(),
            current_value: (*current_value).into(),
            mutable: info.mutable(),
            atomic: info.atomic(),
        });
    }
    descriptors.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(descriptors)
}
