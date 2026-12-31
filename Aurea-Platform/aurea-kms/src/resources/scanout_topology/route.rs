// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::{DrmConnectorId, DrmCrtcId, DrmPlaneId};

/// One observed physical connector-to-CRTC route and its active plane set.
///
/// This is a read-only correlation result, not a reservation, selected render
/// plane, presentation lease or proof of renderer/link/color capabilities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmObservedScanoutRoute {
    pub connector: DrmConnectorId,
    pub crtc: DrmCrtcId,
    pub mode_blob_id: u64,
    pub active_plane_ids: Vec<DrmPlaneId>,
    /// Per-plane role and kernel-advertised format/modifier evidence.
    pub active_planes: Vec<DrmObservedScanoutPlane>,
}

/// One connector with no current CRTC binding in the captured state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrmUnboundScanoutConnector {
    pub connector: DrmConnectorId,
}

/// Capabilities of a plane observed as currently bound to a route's CRTC.
///
/// These are kernel-advertised format and modifier capabilities, not proof
/// that a particular renderer allocation or color pipeline is compatible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmObservedScanoutPlane {
    pub plane: DrmPlaneId,
    pub plane_type: crate::DrmPlaneType,
    pub formats: Vec<u32>,
    pub format_modifiers: Vec<(u32, u64)>,
}
