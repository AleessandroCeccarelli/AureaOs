// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Direct DRM UAPI resource inspection.
//!
//! The caller supplies an already-open descriptor implementing drm-rs
//! interfaces. Descriptor acquisition and lifetime remain with Aurea Session.
//! Discovery remains independent from compositor protocol and rendering state.

use drm::control::{self, Device as ControlDevice, Mode, ModeFlags};
use aurea_drm::{
    parse_edid_identity, DrmConnectorId, DrmConnectorResources, DrmConnectorStatus, DrmCrtcId,
    DrmDisplayMode, DrmPlaneId, DrmResourceSnapshot, EdidIdentity, EdidIdentityError,
};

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
            Self::Connector { connector_id, message } => write!(f, "DRM connector {connector_id} query failed: {message}"),
            Self::Encoder { connector_id, message } => write!(f, "DRM connector {connector_id} encoder query failed: {message}"),
            Self::Crtc { connector_id, message } => write!(f, "DRM connector {connector_id} CRTC query failed: {message}"),
        }
    }
}
impl std::error::Error for DrmResourceScanError {}

fn refresh_millihz(mode: Mode) -> u32 {
    let (_, _, horizontal_total) = mode.hsync();
    let (_, _, vertical_total) = mode.vsync();
    if horizontal_total == 0 || vertical_total == 0 { return 0; }
    let mut numerator = u64::from(mode.clock()) * 1_000_000;
    let mut denominator = u64::from(horizontal_total) * u64::from(vertical_total);
    let flags = mode.flags();
    if flags.contains(ModeFlags::INTERLACE) { numerator = numerator.saturating_mul(2); }
    if flags.contains(ModeFlags::DBLSCAN) { denominator = denominator.saturating_mul(2); }
    denominator = denominator.saturating_mul(u64::from(mode.vscan().max(1)));
    u32::try_from(numerator.saturating_add(denominator / 2) / denominator).unwrap_or(u32::MAX)
}

fn convert_mode(mode: Mode) -> Option<DrmDisplayMode> {
    let (width, height) = mode.size();
    let (_, _, horizontal_total) = mode.hsync();
    let (_, _, vertical_total) = mode.vsync();
    DrmDisplayMode::new(
        u32::from(width), u32::from(height), refresh_millihz(mode), mode.clock(),
        u32::from(horizontal_total), u32::from(vertical_total), mode.flags().bits(),
    )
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
    pub snapshot: DrmResourceSnapshot,
    pub connector_handles: Vec<drm::control::connector::Handle>,
    pub crtc_handles: Vec<drm::control::crtc::Handle>,
}

/// Scans DRM resources once and preserves connector handles from that scan.
pub fn scan_resources_with_connector_handles<D: ControlDevice>(
    device: &D,
) -> Result<DrmResourceScan, DrmResourceScanError> {
    let resources = device.resource_handles()
        .map_err(|error| DrmResourceScanError::ResourceHandles(error.to_string()))?;
    let plane_handles = device.plane_handles()
        .map_err(|error| DrmResourceScanError::PlaneHandles(error.to_string()))?;

    let mut connectors = Vec::with_capacity(resources.connectors().len());
    for handle in resources.connectors() {
        let connector_id = u32::from(*handle);
        let info = device.get_connector(*handle, false)
            .map_err(|error| DrmResourceScanError::Connector { connector_id, message: error.to_string() })?;
        let status = match info.state() {
            control::connector::State::Connected => DrmConnectorStatus::Connected,
            control::connector::State::Disconnected => DrmConnectorStatus::Disconnected,
            _ => DrmConnectorStatus::Unknown,
        };
        let current_mode = info.current_encoder()
            .map(|encoder_handle| device.get_encoder(encoder_handle)
                .map_err(|error| DrmResourceScanError::Encoder { connector_id, message: error.to_string() }))
            .transpose()?
            .and_then(|encoder| encoder.crtc())
            .map(|crtc_handle| device.get_crtc(crtc_handle)
                .map_err(|error| DrmResourceScanError::Crtc { connector_id, message: error.to_string() }))
            .transpose()?
            .and_then(|crtc| crtc.mode())
            .and_then(convert_mode);
        let modes = info.modes().iter().copied().filter_map(convert_mode).collect();
        let encoders = info.encoders().iter().map(|encoder| u32::from(*encoder)).collect();
        connectors.push(DrmConnectorResources::new(
            DrmConnectorId::new(connector_id), status, encoders, modes, current_mode,
        ));
    }
    let crtcs = resources.crtcs().iter().map(|handle| DrmCrtcId::new(u32::from(*handle))).collect();
    let planes = plane_handles.into_iter().map(|handle| DrmPlaneId::new(u32::from(handle))).collect();
    let connector_handles = resources.connectors().to_vec();
    let crtc_handles = resources.crtcs().to_vec();
    Ok(DrmResourceScan {
        snapshot: DrmResourceSnapshot::new(connectors, crtcs, planes),
        connector_handles,
        crtc_handles,
    })
}

/// Reads the current DRM resource inventory.
pub fn scan_resources<D: ControlDevice>(
    device: &D,
) -> Result<DrmResourceSnapshot, DrmResourceScanError> {
    scan_resources_with_connector_handles(device).map(|scan| scan.snapshot)
}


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
            Self::InvalidBlobId => f.write_str("DRM connector EDID property contains an invalid blob ID"),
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
    let property = properties.iter().find(|property| property.name == "EDID")
        .ok_or(DrmConnectorEdidError::MissingProperty)?;
    if property.id == 0 || property.current_value == 0 {
        return Err(DrmConnectorEdidError::InvalidBlobId);
    }
    let bytes = device.get_property_blob(property.current_value)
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
        write!(f, "DRM object {} property scan failed: {}", self.object_id, self.message)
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
    let values = device.get_properties(object)
        .map_err(|error| DrmPropertyScanError { object_id, message: error.to_string() })?;
    let mut descriptors = Vec::with_capacity(values.iter().count());
    for (property_handle, current_value) in values.iter() {
        let info = device.get_property(*property_handle)
            .map_err(|error| DrmPropertyScanError { object_id, message: error.to_string() })?;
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
    Connector { connector_id: u32, message: String },
    Encoder { connector_id: u32, encoder_id: u32, message: String },
    InvalidCrtcMask { connector_id: u32, encoder_id: u32, mask: u32, crtc_count: usize },
}

impl std::fmt::Display for DrmConnectorRoutingScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ResourceHandles(message) => write!(f, "DRM routing resource query failed: {message}"),
            Self::Connector { connector_id, message } => write!(f, "DRM connector {connector_id} routing query failed: {message}"),
            Self::Encoder { connector_id, encoder_id, message } => write!(f, "DRM connector {connector_id} encoder {encoder_id} query failed: {message}"),
            Self::InvalidCrtcMask { connector_id, encoder_id, mask, crtc_count } => write!(
                f, "DRM connector {connector_id} encoder {encoder_id} has CRTC mask {mask:#x} outside {crtc_count} resource entries"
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
    let resources = device.resource_handles()
        .map_err(|error| DrmConnectorRoutingScanError::ResourceHandles(error.to_string()))?;
    scan_connector_routing_with_crtcs(device, connector, resources.crtcs())
}

/// Scans encoder routing against the CRTC handle ordering captured by the
/// caller's resource snapshot, avoiding a second resource enumeration.
pub fn scan_connector_routing_with_crtcs<D: ControlDevice>(
    device: &D,
    connector: drm::control::connector::Handle,
    crtc_handles: &[drm::control::crtc::Handle],
) -> Result<DrmConnectorRoutingObservation, DrmConnectorRoutingScanError> {
    let connector_id = u32::from(connector);
    let connector_info = device.get_connector(connector, false)
        .map_err(|error| DrmConnectorRoutingScanError::Connector {
            connector_id,
            message: error.to_string(),
        })?;

    let mut encoders = Vec::with_capacity(connector_info.encoders().len());
    for encoder_handle in connector_info.encoders() {
        let encoder_id = u32::from(*encoder_handle);
        let info = device.get_encoder(*encoder_handle)
            .map_err(|error| DrmConnectorRoutingScanError::Encoder {
                connector_id,
                encoder_id,
                message: error.to_string(),
            })?;
        let mask = info.possible_crtcs().0;
        if crtc_handles.len() < u32::BITS as usize
            && mask >> crtc_handles.len() != 0
        {
            return Err(DrmConnectorRoutingScanError::InvalidCrtcMask {
                connector_id,
                encoder_id,
                mask,
                crtc_count: crtc_handles.len(),
            });
        }
        let compatible_crtcs = crtc_handles.iter().enumerate()
            .filter_map(|(index, handle)| {
                (mask & (1_u32 << index) != 0)
                    .then_some(DrmCrtcId::new(u32::from(*handle)))
            })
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

/// One DRM plane's basic scanout capability, as reported by GETPLANE.
///
/// This list contains pixel formats only. It does not imply support for any
/// explicit modifier; those are advertised separately by the IN_FORMATS blob.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmPlaneFormatSupport {
    pub plane_id: u32,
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
        write!(f, "DRM plane {} format scan failed: {}", self.plane_id, self.message)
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
    let plane_id = u32::from(plane);
    let info = device.get_plane(plane)
        .map_err(|error| DrmPlaneFormatScanError { plane_id, message: error.to_string() })?;
    let possible_crtcs_mask = info.possible_crtcs().0;
    let mut formats = info.formats().to_vec();
    formats.sort_unstable();
    formats.dedup();
    Ok(DrmPlaneFormatSupport { plane_id, possible_crtcs_mask, formats })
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
    InvalidFormatIndex { modifier_index: usize, format_index: usize },
}

impl std::fmt::Display for DrmPlaneModifierScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PropertyScan(error) => write!(f, "{error}"),
            Self::MissingProperty => f.write_str("DRM plane does not expose IN_FORMATS"),
            Self::InvalidBlobId => f.write_str("DRM IN_FORMATS property contains an invalid blob ID"),
            Self::BlobRead(message) => write!(f, "DRM IN_FORMATS blob read failed: {message}"),
            Self::TruncatedHeader => f.write_str("DRM IN_FORMATS blob header is truncated"),
            Self::UnsupportedVersion(version) => write!(f, "unsupported DRM IN_FORMATS version {version}"),
            Self::UnsupportedFlags(flags) => write!(f, "unsupported DRM IN_FORMATS flags {flags:#x}"),
            Self::InvalidFormatOffset => f.write_str("DRM IN_FORMATS format offset is invalid"),
            Self::InvalidModifierOffset => f.write_str("DRM IN_FORMATS modifier offset is invalid"),
            Self::TruncatedFormats => f.write_str("DRM IN_FORMATS format array is truncated"),
            Self::TruncatedModifiers => f.write_str("DRM IN_FORMATS modifier array is truncated"),
            Self::InvalidFormatIndex { modifier_index, format_index } => write!(
                f, "DRM IN_FORMATS modifier {modifier_index} references missing format index {format_index}"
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
pub fn parse_in_formats_blob(bytes: &[u8]) -> Result<Vec<DrmPlaneFormatModifier>, DrmPlaneModifierScanError> {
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
    let count_formats = usize::try_from(read_u32_le(bytes, 8).ok_or(DrmPlaneModifierScanError::TruncatedHeader)?)
        .map_err(|_| DrmPlaneModifierScanError::TruncatedFormats)?;
    let formats_offset = usize::try_from(read_u32_le(bytes, 12).ok_or(DrmPlaneModifierScanError::TruncatedHeader)?)
        .map_err(|_| DrmPlaneModifierScanError::InvalidFormatOffset)?;
    let count_modifiers = usize::try_from(read_u32_le(bytes, 16).ok_or(DrmPlaneModifierScanError::TruncatedHeader)?)
        .map_err(|_| DrmPlaneModifierScanError::TruncatedHeader)?;
    let modifiers_offset = usize::try_from(read_u32_le(bytes, 20).ok_or(DrmPlaneModifierScanError::TruncatedHeader)?)
        .map_err(|_| DrmPlaneModifierScanError::InvalidModifierOffset)?;

    let formats_bytes = count_formats.checked_mul(4).ok_or(DrmPlaneModifierScanError::TruncatedFormats)?;
    let formats_end = formats_offset.checked_add(formats_bytes).ok_or(DrmPlaneModifierScanError::TruncatedFormats)?;
    if count_formats > 0 && (formats_offset < 24 || formats_offset % 4 != 0) {
        return Err(DrmPlaneModifierScanError::InvalidFormatOffset);
    }
    if formats_end > bytes.len() { return Err(DrmPlaneModifierScanError::TruncatedFormats); }

    const MODIFIER_RECORD_SIZE: usize = 24;
    let modifiers_bytes = count_modifiers.checked_mul(MODIFIER_RECORD_SIZE)
        .ok_or(DrmPlaneModifierScanError::TruncatedModifiers)?;
    let modifiers_end = modifiers_offset.checked_add(modifiers_bytes)
        .ok_or(DrmPlaneModifierScanError::TruncatedModifiers)?;
    if count_modifiers > 0 && (modifiers_offset < 24 || modifiers_offset % 8 != 0) {
        return Err(DrmPlaneModifierScanError::InvalidModifierOffset);
    }
    if modifiers_end > bytes.len() { return Err(DrmPlaneModifierScanError::TruncatedModifiers); }
    if count_formats > 0 && count_modifiers > 0
        && formats_offset < modifiers_end && modifiers_offset < formats_end
    {
        return Err(DrmPlaneModifierScanError::InvalidModifierOffset);
    }

    let mut formats = Vec::with_capacity(count_formats);
    for index in 0..count_formats {
        formats.push(read_u32_le(bytes, formats_offset + index * 4)
            .ok_or(DrmPlaneModifierScanError::TruncatedFormats)?);
    }

    let mut combinations = Vec::new();
    for modifier_index in 0..count_modifiers {
        let base = modifiers_offset + modifier_index * MODIFIER_RECORD_SIZE;
        let format_mask = read_u64_le(bytes, base)
            .ok_or(DrmPlaneModifierScanError::TruncatedModifiers)?;
        let format_offset = usize::try_from(read_u32_le(bytes, base + 8)
            .ok_or(DrmPlaneModifierScanError::TruncatedModifiers)?)
            .map_err(|_| DrmPlaneModifierScanError::InvalidModifierOffset)?;
        let modifier = read_u64_le(bytes, base + 16)
            .ok_or(DrmPlaneModifierScanError::TruncatedModifiers)?;
        for bit in 0..64 {
            if format_mask & (1_u64 << bit) == 0 { continue; }
            let format_index = format_offset.checked_add(bit)
                .ok_or(DrmPlaneModifierScanError::InvalidModifierOffset)?;
            let format = *formats.get(format_index).ok_or(
                DrmPlaneModifierScanError::InvalidFormatIndex { modifier_index, format_index }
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
    let property = properties.iter().find(|property| property.name == "IN_FORMATS")
        .ok_or(DrmPlaneModifierScanError::MissingProperty)?;
    if property.id == 0 || property.current_value == 0 {
        return Err(DrmPlaneModifierScanError::InvalidBlobId);
    }
    let bytes = device.get_property_blob(property.current_value)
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
            None => write!(f, "DRM plane capability enumeration failed: {}", self.message),
        }
    }
}
impl std::error::Error for DrmPlaneCapabilityScanError {}

/// Collects one coherent, data-only scanout capability record per DRM plane.
///
/// CRTC compatibility is preserved as the kernel's bitmask; callers must use
/// the CRTC's index in the current resource ordering, never its object ID.
/// A plane without IN_FORMATS is retained with no explicit modifier pairs.
pub fn scan_plane_capabilities<D: ControlDevice>(
    device: &D,
) -> Result<Vec<super::routing::PlaneScanoutCapabilities>, DrmPlaneCapabilityScanError> {
    let handles = device.plane_handles().map_err(|error| DrmPlaneCapabilityScanError {
        plane_id: None,
        message: error.to_string(),
    })?;
    let mut capabilities = Vec::with_capacity(handles.len());
    for handle in handles {
        let plane_id = u32::from(handle);
        let info = device.get_plane(handle).map_err(|error| DrmPlaneCapabilityScanError {
            plane_id: Some(plane_id),
            message: error.to_string(),
        })?;
        let mut formats = info.formats().to_vec();
        formats.sort_unstable();
        formats.dedup();
        let format_modifiers = match scan_plane_modifiers(device, handle) {
            Ok(support) => support.combinations.into_iter()
                .map(|entry| (entry.format, entry.modifier))
                .collect(),
            Err(DrmPlaneModifierScanError::MissingProperty) => Vec::new(),
            Err(error) => return Err(DrmPlaneCapabilityScanError {
                plane_id: Some(plane_id),
                message: error.to_string(),
            }),
        };
        capabilities.push(super::routing::PlaneScanoutCapabilities {
            plane_id: aurea_drm::DrmPlaneId::new(plane_id),
            possible_crtcs_mask: info.possible_crtcs().0,
            formats,
            format_modifiers,
        });
    }
    capabilities.sort_by_key(|plane| plane.plane_id);
    Ok(capabilities)
}
