// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Active generation lease for one physical presentation target.

use super::KmsPresentationTargetId;

/// Active presentation-target incarnation and its exclusively owned CRTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsActivePresentationTargetGeneration {
    pub target_id: KmsPresentationTargetId,
    pub generation: u64,
    pub crtc_id: u32,
}
