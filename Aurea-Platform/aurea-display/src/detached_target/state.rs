// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resource retirement progress shared by every logical output on one CRTC.

use crate::DisplayOutputId;
use aurea_drm::DrmCrtcId;
use aurea_kms::KmsPresentationTargetId;

#[derive(Debug, Clone)]
pub(super) struct DisplayDetachedTargetState {
    pub(super) presentation_target: KmsPresentationTargetId,
    pub(super) presentation_target_generation: u64,
    pub(super) crtc: DrmCrtcId,
    /// Logical output generations whose physical scanout is owned by this target.
    pub(super) members: Vec<(DisplayOutputId, u64)>,
    /// Framebuffers whose guards still require destruction after scanout detach.
    pub(super) framebuffers_pending: Vec<aurea_drm::DrmFramebufferId>,
    /// Destroyed guards whose lifecycle lease release must be retried.
    pub(super) framebuffer_leases_pending_release: usize,
    pub(super) framebuffers_destroyed: bool,
    pub(super) mode_retirement_started: bool,
    pub(super) mode_blob_id: Option<u64>,
    pub(super) mode_blob_destroyed: bool,
}
