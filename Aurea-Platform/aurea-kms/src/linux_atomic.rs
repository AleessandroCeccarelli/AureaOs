// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native DRM atomic request construction and non-mutating validation.

use aurea_drm::DrmDisplayMode;
use drm::control::{
    atomic::AtomicModeReq,
    connector, crtc, framebuffer, plane,
    property::{Handle as PropertyHandle, RawValue},
    AtomicCommitFlags, Device as ControlDevice, RawResourceHandle, ResourceHandle,
};

/// One property write requested by AureaOS policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrmAtomicPropertyWrite {
    object_id: RawResourceHandle,
    property: PropertyHandle,
    value: RawValue,
}

impl DrmAtomicPropertyWrite {
    pub const fn new(object_id: RawResourceHandle, property: PropertyHandle, value: RawValue) -> Self {
        Self { object_id, property, value }
    }
    pub const fn object_id(self) -> RawResourceHandle { self.object_id }
    pub const fn property(self) -> PropertyHandle { self.property }
    pub const fn value(self) -> RawValue { self.value }
}

/// Errors raised before an atomic request is sent to the kernel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrmAtomicBuildError {
    EmptyRequest,
    DuplicateProperty { object_id: u32, property_id: u32 },
}

impl std::fmt::Display for DrmAtomicBuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyRequest => f.write_str("DRM atomic request has no property writes"),
            Self::DuplicateProperty { object_id, property_id } =>
                write!(f, "DRM atomic request repeats property {property_id} on object {object_id}"),
        }
    }
}
impl std::error::Error for DrmAtomicBuildError {}

/// Canonical AureaOS-owned atomic property request.
///
/// This retains the exact validated property writes independently of drm-rs's
/// private request representation. The same canonical values can therefore
/// feed TEST_ONLY validation and the native UAPI submission adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AureaAtomicRequest {
    writes: Vec<DrmAtomicPropertyWrite>,
}

impl AureaAtomicRequest {
    /// Returns the canonical, deterministically ordered property writes.
    pub fn writes(&self) -> &[DrmAtomicPropertyWrite] {
        &self.writes
    }

    /// Builds the drm-rs request used for TEST_ONLY validation.
    fn to_drm_request(&self) -> AtomicModeReq {
        let mut request = AtomicModeReq::new();
        for write in &self.writes {
            request.add_raw_property(write.object_id, write.property, write.value);
        }
        request
    }
}

/// Builds the canonical request after rejecting empty or duplicate property writes.
///
/// Object/property identifiers must have been resolved from the current
/// descriptor's property catalogs and must not survive descriptor recreation.
pub fn build_atomic_request(
    writes: &[DrmAtomicPropertyWrite],
) -> Result<AureaAtomicRequest, DrmAtomicBuildError> {
    if writes.is_empty() { return Err(DrmAtomicBuildError::EmptyRequest); }
    let mut ordered = writes.to_vec();
    ordered.sort_by_key(|write| (u32::from(write.object_id), u32::from(write.property)));
    for pair in ordered.windows(2) {
        if pair[0].object_id == pair[1].object_id && pair[0].property == pair[1].property {
            return Err(DrmAtomicBuildError::DuplicateProperty {
                object_id: u32::from(pair[0].object_id),
                property_id: u32::from(pair[0].property),
            });
        }
    }
    Ok(AureaAtomicRequest { writes: ordered })
}

/// Property handles required to place one framebuffer on one CRTC and connector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsModesetProperties {
    pub connector_crtc_id: PropertyHandle,
    pub crtc_mode_id: PropertyHandle,
    pub crtc_active: PropertyHandle,
    pub plane_fb_id: PropertyHandle,
    pub plane_crtc_id: PropertyHandle,
    pub plane_src_x: PropertyHandle,
    pub plane_src_y: PropertyHandle,
    pub plane_src_w: PropertyHandle,
    pub plane_src_h: PropertyHandle,
    pub plane_crtc_x: PropertyHandle,
    pub plane_crtc_y: PropertyHandle,
    pub plane_crtc_w: PropertyHandle,
    pub plane_crtc_h: PropertyHandle,
}

/// Errors while translating one selected output mode into atomic writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsModesetBuildError {
    ZeroModeBlob,
    ZeroFramebuffer,
    ZeroConnector,
    ZeroCrtc,
    ZeroPlane,
    SourceDimensionOverflow,
}

/// Builds the connector, CRTC and primary-plane writes for a full modeset.
///
/// All property handles must have been resolved by exact name from the current
/// device/object catalogs. The mode blob must remain alive until a later
/// successful commit no longer references it. The framebuffer must remain
/// alive until scanout has moved away from it and its completion was received.
pub fn build_modeset_writes(
    connector_handle: connector::Handle,
    crtc_handle: crtc::Handle,
    plane_handle: plane::Handle,
    framebuffer_handle: framebuffer::Handle,
    mode_blob_id: u64,
    mode: DrmDisplayMode,
    properties: KmsModesetProperties,
) -> Result<Vec<DrmAtomicPropertyWrite>, KmsModesetBuildError> {
    let connector_id = u32::from(connector_handle);
    let crtc_id = u32::from(crtc_handle);
    let plane_id = u32::from(plane_handle);
    let framebuffer_id = u32::from(framebuffer_handle);
    if connector_id == 0 { return Err(KmsModesetBuildError::ZeroConnector); }
    if crtc_id == 0 { return Err(KmsModesetBuildError::ZeroCrtc); }
    if plane_id == 0 { return Err(KmsModesetBuildError::ZeroPlane); }
    if framebuffer_id == 0 { return Err(KmsModesetBuildError::ZeroFramebuffer); }
    if mode_blob_id == 0 { return Err(KmsModesetBuildError::ZeroModeBlob); }
    // DRM plane source coordinates are unsigned 16.16 fixed-point values.
    // A shift alone does not detect high bits discarded by the operation, so
    // use checked multiplication to reject dimensions that cannot be encoded.
    const SOURCE_SCALE: u32 = 1 << 16;
    let source_width = mode.width().checked_mul(SOURCE_SCALE)
        .filter(|value| *value != 0)
        .ok_or(KmsModesetBuildError::SourceDimensionOverflow)?;
    let source_height = mode.height().checked_mul(SOURCE_SCALE)
        .filter(|value| *value != 0)
        .ok_or(KmsModesetBuildError::SourceDimensionOverflow)?;

    Ok(vec![
        property_write(connector_handle, properties.connector_crtc_id, crtc_id),
        property_write(crtc_handle, properties.crtc_mode_id, mode_blob_id),
        property_write(crtc_handle, properties.crtc_active, 1_u64),
        property_write(plane_handle, properties.plane_fb_id, framebuffer_id),
        property_write(plane_handle, properties.plane_crtc_id, crtc_id),
        property_write(plane_handle, properties.plane_src_x, 0_u64),
        property_write(plane_handle, properties.plane_src_y, 0_u64),
        property_write(plane_handle, properties.plane_src_w, u64::from(source_width)),
        property_write(plane_handle, properties.plane_src_h, u64::from(source_height)),
        property_write(plane_handle, properties.plane_crtc_x, 0_u64),
        property_write(plane_handle, properties.plane_crtc_y, 0_u64),
        property_write(plane_handle, properties.plane_crtc_w, u64::from(mode.width())),
        property_write(plane_handle, properties.plane_crtc_h, u64::from(mode.height())),
    ])
}

/// Asks the kernel to validate an atomic request without applying it.
///
/// TEST_ONLY is always set. ALLOW_MODESET is supplied only when explicitly
/// requested. This function never submits a real commit.
pub fn test_atomic_request<D: ControlDevice>(
    device: &D,
    request: AtomicModeReq,
    allow_modeset: bool,
) -> Result<(), String> {
    let flags = if allow_modeset {
        AtomicCommitFlags::TEST_ONLY | AtomicCommitFlags::ALLOW_MODESET
    } else {
        AtomicCommitFlags::TEST_ONLY
    };
    device.atomic_commit(flags, request).map_err(|error| error.to_string())
}


/// Converts a property ID observed in the current DRM object's catalog into
/// drm-rs's typed property handle. Zero is never a valid kernel property ID.
///
/// The returned handle is only meaningful for the descriptor/object instance
/// from which the property catalog was read; callers must discard it on
/// disconnect, descriptor close or device reactivation.
pub fn property_handle_from_id(property_id: u32) -> Option<PropertyHandle> {
    std::num::NonZeroU32::new(property_id).map(PropertyHandle::from)
}

/// Creates a property write using a typed kernel resource handle.
pub fn property_write<H: ResourceHandle>(
    object: H,
    property: PropertyHandle,
    value: impl Into<RawValue>,
) -> DrmAtomicPropertyWrite {
    DrmAtomicPropertyWrite::new(object.into(), property, value.into())
}


/// An atomic request that passed a kernel TEST_ONLY validation.
///
/// The token owns the exact request that was validated. The kernel still
/// revalidates it at commit time because connector state and resources can
/// change between validation and submission.
#[derive(Debug, Clone)]
pub struct ValidatedAtomicRequest {
    canonical: AureaAtomicRequest,
    allow_modeset: bool,
}

impl ValidatedAtomicRequest {
    pub const fn allows_modeset(&self) -> bool { self.allow_modeset }

    /// Returns the exact canonical property writes that passed TEST_ONLY.
    pub fn canonical_request(&self) -> &AureaAtomicRequest {
        &self.canonical
    }
}

/// Validates an atomic request and retains it for a subsequent commit.
pub fn validate_atomic_request<D: ControlDevice>(
    device: &D,
    request: &AureaAtomicRequest,
    allow_modeset: bool,
) -> Result<ValidatedAtomicRequest, String> {
    let flags = if allow_modeset {
        AtomicCommitFlags::TEST_ONLY | AtomicCommitFlags::ALLOW_MODESET
    } else {
        AtomicCommitFlags::TEST_ONLY
    };
    device.atomic_commit(flags, request.to_drm_request())
        .map_err(|error| error.to_string())?;
    Ok(ValidatedAtomicRequest { canonical: request.clone(), allow_modeset })
}

/// Submits a validated request asynchronously and asks for a page-flip event.
///
/// The descriptor owner must drain and match the completion event before
/// retiring scanout buffers. The kernel performs final validation again.
pub fn commit_atomic_request<D: ControlDevice>(
    device: &D,
    validated: ValidatedAtomicRequest,
) -> Result<(), String> {
    let mut flags = AtomicCommitFlags::NONBLOCK | AtomicCommitFlags::PAGE_FLIP_EVENT;
    if validated.allow_modeset {
        flags |= AtomicCommitFlags::ALLOW_MODESET;
    }
    device.atomic_commit(flags, validated.canonical.to_drm_request())
        .map_err(|error| error.to_string())
}
