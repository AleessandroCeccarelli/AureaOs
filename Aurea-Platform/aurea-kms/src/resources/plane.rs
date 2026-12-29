// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use super::properties::{DrmPropertyScanError, scan_object_properties};
use crate::routing::DrmPlaneType;
use drm::control::Device as ControlDevice;
/// Converts drm-rs' opaque CRTC filter into a mask using the exact
/// resource-handle ordering captured by the caller's discovery pass.
fn crtc_mask_for_filter(
    resources: &drm::control::ResourceHandles,
    filter: drm::control::CrtcListFilter,
) -> Result<u32, String> {
    let crtcs = resources.crtcs();
    if crtcs.len() > u32::BITS as usize {
        return Err("DRM resource snapshot exposes more than 32 CRTCs".into());
    }
    let supported = resources.filter_crtcs(filter);
    Ok(crtcs.iter().enumerate().fold(0_u32, |mask, (index, crtc)| {
        if supported.contains(crtc) {
            mask | (1_u32 << index)
        } else {
            mask
        }
    }))
}

/// Reads the immutable DRM plane `type` property.
fn scan_plane_type<D: ControlDevice>(
    device: &D,
    plane: drm::control::plane::Handle,
) -> Result<DrmPlaneType, String> {
    let plane_id = u32::from(plane);
    let properties = scan_object_properties(device, plane, plane_id)
        .map_err(|error| error.to_string())?;
    let raw = properties
        .iter()
        .find(|property| property.name == "type")
        .map(|property| property.current_value)
        .ok_or_else(|| "DRM plane does not expose its required type property".to_owned())?;
    Ok(DrmPlaneType::from_raw(raw))
}

/// One DRM plane's basic scanout capability, as reported by GETPLANE.
///
/// This list contains pixel formats only. It does not imply support for any
/// explicit modifier; those are advertised separately by the IN_FORMATS blob.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmPlaneFormatSupport {
    pub plane_id: u32,
    pub plane_type: DrmPlaneType,
    pub possible_crtcs_mask: u32,
    pub formats: Vec<u32>,
}

/// Errors returned while inspecting a plane's basic scanout capabilities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmPlaneFormatScanError {
    pub plane_id: u32,
    pub message: String,
}

impl std::fmt::Display for DrmPlaneFormatScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "DRM plane {} format scan failed: {}",
            self.plane_id, self.message
        )
    }
}
impl std::error::Error for DrmPlaneFormatScanError {}

/// Reads the pixel formats and CRTC compatibility mask for one DRM plane.
///
/// The kernel's GETPLANE format list describes formats supported without
/// explicit modifiers. It must not be interpreted as a modifier capability
/// list or used to approve a modifier-backed buffer.
pub fn scan_plane_formats<D: ControlDevice>(
    device: &D,
    plane: drm::control::plane::Handle,
) -> Result<DrmPlaneFormatSupport, DrmPlaneFormatScanError> {
    let resources = device
        .resource_handles()
        .map_err(|error| DrmPlaneFormatScanError {
            plane_id: u32::from(plane),
            message: error.to_string(),
        })?;
    scan_plane_formats_with_resources(device, plane, &resources)
}

fn scan_plane_formats_with_resources<D: ControlDevice>(
    device: &D,
    plane: drm::control::plane::Handle,
    resources: &drm::control::ResourceHandles,
) -> Result<DrmPlaneFormatSupport, DrmPlaneFormatScanError> {
    let plane_id = u32::from(plane);
    let info = device
        .get_plane(plane)
        .map_err(|error| DrmPlaneFormatScanError {
            plane_id,
            message: error.to_string(),
        })?;
    let plane_type = scan_plane_type(device, plane)
        .map_err(|message| DrmPlaneFormatScanError { plane_id, message })?;
    let possible_crtcs_mask = crtc_mask_for_filter(resources, info.possible_crtcs())
        .map_err(|message| DrmPlaneFormatScanError { plane_id, message })?;
    let mut formats = info.formats().to_vec();
    formats.sort_unstable();
    formats.dedup();
    Ok(DrmPlaneFormatSupport {
        plane_id,
        plane_type,
        possible_crtcs_mask,
        formats,
    })
}

/// One pixel-format/modifier pair advertised by a DRM plane's IN_FORMATS blob.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DrmPlaneFormatModifier {
    pub format: u32,
    pub modifier: u64,
}

/// Parsed IN_FORMATS capabilities for one plane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmPlaneModifierSupport {
    pub plane_id: u32,
    pub blob_id: u64,
    pub combinations: Vec<DrmPlaneFormatModifier>,
}

/// Errors while reading or parsing the DRM IN_FORMATS property blob.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrmPlaneModifierScanError {
    PropertyScan(DrmPropertyScanError),
    MissingProperty,
    InvalidBlobId,
    BlobRead(String),
    TruncatedHeader,
    UnsupportedVersion(u32),
    UnsupportedFlags(u32),
    InvalidFormatOffset,
    InvalidModifierOffset,
    TruncatedFormats,
    TruncatedModifiers,
    InvalidFormatIndex {
        modifier_index: usize,
        format_index: usize,
    },
}

impl std::fmt::Display for DrmPlaneModifierScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PropertyScan(error) => write!(f, "{error}"),
            Self::MissingProperty => f.write_str("DRM plane does not expose IN_FORMATS"),
            Self::InvalidBlobId => {
                f.write_str("DRM IN_FORMATS property contains an invalid blob ID")
            }
            Self::BlobRead(message) => write!(f, "DRM IN_FORMATS blob read failed: {message}"),
            Self::TruncatedHeader => f.write_str("DRM IN_FORMATS blob header is truncated"),
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported DRM IN_FORMATS version {version}")
            }
            Self::UnsupportedFlags(flags) => {
                write!(f, "unsupported DRM IN_FORMATS flags {flags:#x}")
            }
            Self::InvalidFormatOffset => f.write_str("DRM IN_FORMATS format offset is invalid"),
            Self::InvalidModifierOffset => f.write_str("DRM IN_FORMATS modifier offset is invalid"),
            Self::TruncatedFormats => f.write_str("DRM IN_FORMATS format array is truncated"),
            Self::TruncatedModifiers => f.write_str("DRM IN_FORMATS modifier array is truncated"),
            Self::InvalidFormatIndex {
                modifier_index,
                format_index,
            } => write!(
                f,
                "DRM IN_FORMATS modifier {modifier_index} references missing format index {format_index}"
            ),
        }
    }
}
impl std::error::Error for DrmPlaneModifierScanError {}

fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let value: [u8; 4] = bytes.get(offset..end)?.try_into().ok()?;
    Some(u32::from_le_bytes(value))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Option<u64> {
    let end = offset.checked_add(8)?;
    let value: [u8; 8] = bytes.get(offset..end)?.try_into().ok()?;
    Some(u64::from_le_bytes(value))
}

/// Parses the kernel drm_format_modifier_blob wire layout without trusting
/// offsets or counts supplied by the driver.
pub fn parse_in_formats_blob(
    bytes: &[u8],
) -> Result<Vec<DrmPlaneFormatModifier>, DrmPlaneModifierScanError> {
    if bytes.len() < 24 {
        return Err(DrmPlaneModifierScanError::TruncatedHeader);
    }
    let version = read_u32_le(bytes, 0).ok_or(DrmPlaneModifierScanError::TruncatedHeader)?;
    if version != 1 {
        return Err(DrmPlaneModifierScanError::UnsupportedVersion(version));
    }
    let flags = read_u32_le(bytes, 4).ok_or(DrmPlaneModifierScanError::TruncatedHeader)?;
    if flags != 0 {
        return Err(DrmPlaneModifierScanError::UnsupportedFlags(flags));
    }
    let count_formats =
        usize::try_from(read_u32_le(bytes, 8).ok_or(DrmPlaneModifierScanError::TruncatedHeader)?)
            .map_err(|_| DrmPlaneModifierScanError::TruncatedFormats)?;
    let formats_offset =
        usize::try_from(read_u32_le(bytes, 12).ok_or(DrmPlaneModifierScanError::TruncatedHeader)?)
            .map_err(|_| DrmPlaneModifierScanError::InvalidFormatOffset)?;
    let count_modifiers =
        usize::try_from(read_u32_le(bytes, 16).ok_or(DrmPlaneModifierScanError::TruncatedHeader)?)
            .map_err(|_| DrmPlaneModifierScanError::TruncatedHeader)?;
    let modifiers_offset =
        usize::try_from(read_u32_le(bytes, 20).ok_or(DrmPlaneModifierScanError::TruncatedHeader)?)
            .map_err(|_| DrmPlaneModifierScanError::InvalidModifierOffset)?;

    let formats_bytes = count_formats
        .checked_mul(4)
        .ok_or(DrmPlaneModifierScanError::TruncatedFormats)?;
    let formats_end = formats_offset
        .checked_add(formats_bytes)
        .ok_or(DrmPlaneModifierScanError::TruncatedFormats)?;
    if count_formats > 0 && (formats_offset < 24 || formats_offset % 4 != 0) {
        return Err(DrmPlaneModifierScanError::InvalidFormatOffset);
    }
    if formats_end > bytes.len() {
        return Err(DrmPlaneModifierScanError::TruncatedFormats);
    }

    const MODIFIER_RECORD_SIZE: usize = 24;
    let modifiers_bytes = count_modifiers
        .checked_mul(MODIFIER_RECORD_SIZE)
        .ok_or(DrmPlaneModifierScanError::TruncatedModifiers)?;
    let modifiers_end = modifiers_offset
        .checked_add(modifiers_bytes)
        .ok_or(DrmPlaneModifierScanError::TruncatedModifiers)?;
    if count_modifiers > 0 && (modifiers_offset < 24 || modifiers_offset % 8 != 0) {
        return Err(DrmPlaneModifierScanError::InvalidModifierOffset);
    }
    if modifiers_end > bytes.len() {
        return Err(DrmPlaneModifierScanError::TruncatedModifiers);
    }
    if count_formats > 0
        && count_modifiers > 0
        && formats_offset < modifiers_end
        && modifiers_offset < formats_end
    {
        return Err(DrmPlaneModifierScanError::InvalidModifierOffset);
    }

    let mut formats = Vec::with_capacity(count_formats);
    for index in 0..count_formats {
        formats.push(
            read_u32_le(bytes, formats_offset + index * 4)
                .ok_or(DrmPlaneModifierScanError::TruncatedFormats)?,
        );
    }

    let mut combinations = Vec::new();
    for modifier_index in 0..count_modifiers {
        let base = modifiers_offset + modifier_index * MODIFIER_RECORD_SIZE;
        let format_mask =
            read_u64_le(bytes, base).ok_or(DrmPlaneModifierScanError::TruncatedModifiers)?;
        let format_offset = usize::try_from(
            read_u32_le(bytes, base + 8).ok_or(DrmPlaneModifierScanError::TruncatedModifiers)?,
        )
        .map_err(|_| DrmPlaneModifierScanError::InvalidModifierOffset)?;
        let modifier =
            read_u64_le(bytes, base + 16).ok_or(DrmPlaneModifierScanError::TruncatedModifiers)?;
        for bit in 0..64 {
            if format_mask & (1_u64 << bit) == 0 {
                continue;
            }
            let format_index = format_offset
                .checked_add(bit)
                .ok_or(DrmPlaneModifierScanError::InvalidModifierOffset)?;
            let format = *formats.get(format_index).ok_or(
                DrmPlaneModifierScanError::InvalidFormatIndex {
                    modifier_index,
                    format_index,
                },
            )?;
            combinations.push(DrmPlaneFormatModifier { format, modifier });
        }
    }
    combinations.sort_by_key(|entry| (entry.format, entry.modifier));
    combinations.dedup();
    Ok(combinations)
}

/// Reads and parses the IN_FORMATS property of a plane from the current device.
pub fn scan_plane_modifiers<D: ControlDevice>(
    device: &D,
    plane: drm::control::plane::Handle,
) -> Result<DrmPlaneModifierSupport, DrmPlaneModifierScanError> {
    let plane_id = u32::from(plane);
    let properties = scan_object_properties(device, plane, plane_id)
        .map_err(DrmPlaneModifierScanError::PropertyScan)?;
    let property = properties
        .iter()
        .find(|property| property.name == "IN_FORMATS")
        .ok_or(DrmPlaneModifierScanError::MissingProperty)?;
    if property.id == 0 || property.current_value == 0 {
        return Err(DrmPlaneModifierScanError::InvalidBlobId);
    }
    let bytes = device
        .get_property_blob(property.current_value)
        .map_err(|error| DrmPlaneModifierScanError::BlobRead(error.to_string()))?;
    let combinations = parse_in_formats_blob(&bytes)?;
    Ok(DrmPlaneModifierSupport {
        plane_id,
        blob_id: property.current_value,
        combinations,
    })
}

/// Failure while collecting the complete scanout capabilities of DRM planes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmPlaneCapabilityScanError {
    pub plane_id: Option<u32>,
    pub message: String,
}

impl std::fmt::Display for DrmPlaneCapabilityScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.plane_id {
            Some(id) => write!(f, "DRM plane {id} capability scan failed: {}", self.message),
            None => write!(
                f,
                "DRM plane capability enumeration failed: {}",
                self.message
            ),
        }
    }
}
impl std::error::Error for DrmPlaneCapabilityScanError {}

/// Collects one coherent, data-only scanout capability record per DRM plane.
///
/// CRTC compatibility is preserved as the kernel's bitmask; callers must use
/// the CRTC's index in the current resource ordering, never its object ID.
/// A plane without IN_FORMATS is retained with no explicit modifier pairs.
pub fn scan_plane_capabilities_for_handles<D: ControlDevice>(
    device: &D,
    handles: &[drm::control::plane::Handle],
) -> Result<Vec<crate::routing::PlaneScanoutCapabilities>, DrmPlaneCapabilityScanError> {
    let resources = device
        .resource_handles()
        .map_err(|error| DrmPlaneCapabilityScanError {
            plane_id: None,
            message: error.to_string(),
        })?;
    scan_plane_capabilities_for_handles_with_resources(device, handles, &resources)
}

/// Scans captured plane handles using the exact resource ordering that
/// produced the associated CRTC inventory. No second resource enumeration
/// is performed while interpreting plane CRTC masks.
pub fn scan_plane_capabilities_for_handles_with_resources<D: ControlDevice>(
    device: &D,
    handles: &[drm::control::plane::Handle],
    resources: &drm::control::ResourceHandles,
) -> Result<Vec<crate::routing::PlaneScanoutCapabilities>, DrmPlaneCapabilityScanError> {
    let mut capabilities = Vec::with_capacity(handles.len());
    for handle in handles.iter().copied() {
        let plane_id = u32::from(handle);
        let info = device
            .get_plane(handle)
            .map_err(|error| DrmPlaneCapabilityScanError {
                plane_id: Some(plane_id),
                message: error.to_string(),
            })?;
        let plane_type = scan_plane_type(device, handle).map_err(|message| {
            DrmPlaneCapabilityScanError {
                plane_id: Some(plane_id),
                message,
            }
        })?;
        let mut formats = info.formats().to_vec();
        formats.sort_unstable();
        formats.dedup();
        let format_modifiers = match scan_plane_modifiers(device, handle) {
            Ok(support) => support
                .combinations
                .into_iter()
                .map(|entry| (entry.format, entry.modifier))
                .collect(),
            Err(DrmPlaneModifierScanError::MissingProperty) => Vec::new(),
            Err(error) => {
                return Err(DrmPlaneCapabilityScanError {
                    plane_id: Some(plane_id),
                    message: error.to_string(),
                });
            }
        };
        capabilities.push(crate::routing::PlaneScanoutCapabilities {
            plane_id: aurea_drm::DrmPlaneId::new(plane_id),
            plane_type,
            possible_crtcs_mask: crtc_mask_for_filter(resources, info.possible_crtcs()).map_err(
                |message| DrmPlaneCapabilityScanError {
                    plane_id: Some(plane_id),
                    message,
                },
            )?,
            formats,
            format_modifiers,
        });
    }
    capabilities.sort_by_key(|plane| plane.plane_id);
    Ok(capabilities)
}

/// Enumerates plane handles and scans their capabilities as a standalone pass.
///
/// Callers composing a larger resource snapshot should prefer
/// `scan_plane_capabilities_for_handles` with handles retained by that scan.
pub fn scan_plane_capabilities<D: ControlDevice>(
    device: &D,
) -> Result<Vec<crate::routing::PlaneScanoutCapabilities>, DrmPlaneCapabilityScanError> {
    let handles = device
        .plane_handles()
        .map_err(|error| DrmPlaneCapabilityScanError {
            plane_id: None,
            message: error.to_string(),
        })?;
    scan_plane_capabilities_for_handles(device, &handles)
}
