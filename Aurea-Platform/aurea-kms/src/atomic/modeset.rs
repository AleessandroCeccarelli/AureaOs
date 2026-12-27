// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Translation of one selected output mode into canonical atomic property writes.

use aurea_drm::{DrmConnectorId, DrmCrtcId, DrmDisplayMode, DrmFramebufferId, DrmPlaneId};
use drm::control::{connector, crtc, framebuffer, plane, property::Handle as PropertyHandle};

use super::request::{DrmAtomicPropertyWrite, property_write};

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
    PlaneIdentityMismatch,
    FramebufferIdentityMismatch,
    ConnectorIdentityMismatch,
    CrtcIdentityMismatch,
    ModeIdentityMismatch,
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
    if connector_id == 0 {
        return Err(KmsModesetBuildError::ZeroConnector);
    }
    if crtc_id == 0 {
        return Err(KmsModesetBuildError::ZeroCrtc);
    }
    if plane_id == 0 {
        return Err(KmsModesetBuildError::ZeroPlane);
    }
    if framebuffer_id == 0 {
        return Err(KmsModesetBuildError::ZeroFramebuffer);
    }
    if mode_blob_id == 0 {
        return Err(KmsModesetBuildError::ZeroModeBlob);
    }
    // DRM plane source coordinates are unsigned 16.16 fixed-point values.
    // A shift alone does not detect high bits discarded by the operation, so
    // use checked multiplication to reject dimensions that cannot be encoded.
    const SOURCE_SCALE: u32 = 1 << 16;
    let source_width = mode
        .width()
        .checked_mul(SOURCE_SCALE)
        .filter(|value| *value != 0)
        .ok_or(KmsModesetBuildError::SourceDimensionOverflow)?;
    let source_height = mode
        .height()
        .checked_mul(SOURCE_SCALE)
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
        property_write(
            plane_handle,
            properties.plane_src_w,
            u64::from(source_width),
        ),
        property_write(
            plane_handle,
            properties.plane_src_h,
            u64::from(source_height),
        ),
        property_write(plane_handle, properties.plane_crtc_x, 0_u64),
        property_write(plane_handle, properties.plane_crtc_y, 0_u64),
        property_write(
            plane_handle,
            properties.plane_crtc_w,
            u64::from(mode.width()),
        ),
        property_write(
            plane_handle,
            properties.plane_crtc_h,
            u64::from(mode.height()),
        ),
    ])
}


/// Builds a modeset only when the supplied kernel handles match the exact
/// plane and framebuffer identities retained by the prepared Display resource.
///
/// This closes the gap between candidate selection and atomic request
/// construction: callers cannot accidentally pair a prepared framebuffer
/// with a different plane while reusing otherwise valid property catalogs.
pub fn build_prepared_modeset_writes(
    connector_handle: connector::Handle,
    crtc_handle: crtc::Handle,
    plane_handle: plane::Handle,
    framebuffer_handle: framebuffer::Handle,
    expected_connector: DrmConnectorId,
    expected_crtc: DrmCrtcId,
    expected_plane: DrmPlaneId,
    expected_framebuffer: DrmFramebufferId,
    expected_mode: DrmDisplayMode,
    mode_blob_id: u64,
    mode: DrmDisplayMode,
    properties: KmsModesetProperties,
) -> Result<Vec<DrmAtomicPropertyWrite>, KmsModesetBuildError> {
    if u32::from(connector_handle) != expected_connector.raw() {
        return Err(KmsModesetBuildError::ConnectorIdentityMismatch);
    }
    if u32::from(crtc_handle) != expected_crtc.raw() {
        return Err(KmsModesetBuildError::CrtcIdentityMismatch);
    }
    if mode != expected_mode {
        return Err(KmsModesetBuildError::ModeIdentityMismatch);
    }
    if u32::from(plane_handle) != expected_plane.raw() {
        return Err(KmsModesetBuildError::PlaneIdentityMismatch);
    }
    if u32::from(framebuffer_handle) != expected_framebuffer.raw() {
        return Err(KmsModesetBuildError::FramebufferIdentityMismatch);
    }
    build_modeset_writes(
        connector_handle,
        crtc_handle,
        plane_handle,
        framebuffer_handle,
        mode_blob_id,
        mode,
        properties,
    )
}
