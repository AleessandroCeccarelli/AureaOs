// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Snapshot-local, data-only DRM object property catalogs.

use drm::control::{self, Device as ControlDevice};

use super::properties::{DrmPropertyDescriptor, DrmPropertyScanError, scan_object_properties};

/// Complete property catalog for one connector from the captured resource scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmConnectorPropertyCatalog {
    pub object_id: u32,
    pub properties: Vec<DrmPropertyDescriptor>,
}

/// Complete property catalog for one CRTC from the captured resource scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmCrtcPropertyCatalog {
    pub object_id: u32,
    pub properties: Vec<DrmPropertyDescriptor>,
}

/// Complete property catalog for one plane from the captured plane scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmPlanePropertyCatalog {
    pub object_id: u32,
    pub properties: Vec<DrmPropertyDescriptor>,
}

/// Property catalogs for every connector, CRTC and plane in one captured
/// resource/plane handle set. This value contains no live DRM handles.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DrmResourcePropertyCatalogs {
    pub connectors: Vec<DrmConnectorPropertyCatalog>,
    pub crtcs: Vec<DrmCrtcPropertyCatalog>,
    pub planes: Vec<DrmPlanePropertyCatalog>,
}

/// Failure to obtain a complete property-catalog set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrmResourcePropertyCatalogError {
    DuplicateObject { kind: &'static str, object_id: u32 },
    Connector(DrmPropertyScanError),
    Crtc(DrmPropertyScanError),
    Plane(DrmPropertyScanError),
}

impl std::fmt::Display for DrmResourcePropertyCatalogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateObject { kind, object_id } => write!(
                f,
                "duplicate DRM {kind} object {object_id} in captured handles"
            ),
            Self::Connector(error) | Self::Crtc(error) | Self::Plane(error) => write!(f, "{error}"),
        }
    }
}
impl std::error::Error for DrmResourcePropertyCatalogError {}

/// Reads complete property catalogs using only the handles from the caller's
/// already captured resource enumeration. No resource enumeration is repeated.
pub fn scan_resource_property_catalogs<D: ControlDevice>(
    device: &D,
    resources: &control::ResourceHandles,
    plane_handles: &[control::plane::Handle],
) -> Result<DrmResourcePropertyCatalogs, DrmResourcePropertyCatalogError> {
    let mut result = DrmResourcePropertyCatalogs {
        connectors: Vec::with_capacity(resources.connectors().len()),
        crtcs: Vec::with_capacity(resources.crtcs().len()),
        planes: Vec::with_capacity(plane_handles.len()),
    };

    for handle in resources.connectors() {
        let object_id = u32::from(*handle);
        if result
            .connectors
            .iter()
            .any(|entry: &DrmConnectorPropertyCatalog| entry.object_id == object_id)
        {
            return Err(DrmResourcePropertyCatalogError::DuplicateObject {
                kind: "connector",
                object_id,
            });
        }
        let properties = scan_object_properties(device, *handle, object_id)
            .map_err(DrmResourcePropertyCatalogError::Connector)?;
        result.connectors.push(DrmConnectorPropertyCatalog {
            object_id,
            properties,
        });
    }

    for handle in resources.crtcs() {
        let object_id = u32::from(*handle);
        if result
            .crtcs
            .iter()
            .any(|entry: &DrmCrtcPropertyCatalog| entry.object_id == object_id)
        {
            return Err(DrmResourcePropertyCatalogError::DuplicateObject {
                kind: "CRTC",
                object_id,
            });
        }
        let properties = scan_object_properties(device, *handle, object_id)
            .map_err(DrmResourcePropertyCatalogError::Crtc)?;
        result.crtcs.push(DrmCrtcPropertyCatalog {
            object_id,
            properties,
        });
    }

    for handle in plane_handles.iter().copied() {
        let object_id = u32::from(handle);
        if result
            .planes
            .iter()
            .any(|entry: &DrmPlanePropertyCatalog| entry.object_id == object_id)
        {
            return Err(DrmResourcePropertyCatalogError::DuplicateObject {
                kind: "plane",
                object_id,
            });
        }
        let properties = scan_object_properties(device, handle, object_id)
            .map_err(DrmResourcePropertyCatalogError::Plane)?;
        result.planes.push(DrmPlanePropertyCatalog {
            object_id,
            properties,
        });
    }

    result.connectors.sort_by_key(|entry| entry.object_id);
    result.crtcs.sort_by_key(|entry| entry.object_id);
    result.planes.sort_by_key(|entry| entry.object_id);
    Ok(result)
}
