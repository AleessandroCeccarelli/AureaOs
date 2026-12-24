// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Direct DRM UAPI resource inspection.
//!
//! The caller supplies an already-open descriptor implementing drm-rs
//! interfaces. Descriptor acquisition and lifetime remain with Aurea Session.
//! No Smithay backend types participate in discovery.

use drm::control::{self, Device as ControlDevice, Mode, ModeFlags};
use aurea_drm::{
    DrmConnectorId, DrmConnectorResources, DrmConnectorStatus, DrmCrtcId,
    DrmDisplayMode, DrmPlaneId, DrmResourceSnapshot,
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
pub fn scan_resources<D: ControlDevice>(device: &D) -> Result<DrmResourceSnapshot, DrmResourceScanError> {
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
    Ok(DrmResourceSnapshot::new(connectors, crtcs, planes))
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
