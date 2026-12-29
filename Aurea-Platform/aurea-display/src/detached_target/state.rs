// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resource retirement progress shared by every logical output on one CRTC.

use aurea_drm::DrmCrtcId;
use aurea_kms::KmsPresentationTargetId;

#[derive(Debug, Clone)]
pub(super) struct DisplayDetachedTargetState {
    pub(super) presentation_target: KmsPresentationTargetId,
    pub(super) presentation_target_generation: u64,
    pub(super) crtc: DrmCrtcId,
    pub(super) framebuffers: Vec<aurea_drm::DrmFramebufferId>,
    pub(super) framebuffers_pending: Vec<aurea_drm::DrmFramebufferId>,
    pub(super) framebuffers_destroyed: bool,
    pub(super) mode_retirement_started: bool,
    pub(super) mode_blob_destroyed: bool,
}
