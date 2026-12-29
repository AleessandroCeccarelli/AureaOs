// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Identity and retirement progress retained for one detached logical output.

use aurea_drm::DrmCrtcId;
use aurea_kms::KmsPresentationTargetId;

#[derive(Debug, Clone)]
pub(super) struct DisplayDetachedOutputState {
    pub(super) generation: u64,
    pub(super) presentation_target: KmsPresentationTargetId,
    pub(super) presentation_target_generation: u64,
    pub(super) crtc: DrmCrtcId,
    pub(super) framebuffers: Vec<aurea_drm::DrmFramebufferId>,
    pub(super) framebuffers_pending: Vec<aurea_drm::DrmFramebufferId>,
    pub(super) framebuffers_destroyed: bool,
    pub(super) mode_retirement_started: bool,
    pub(super) mode_blob_destroyed: bool,
}
