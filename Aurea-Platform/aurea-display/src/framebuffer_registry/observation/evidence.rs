// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit ownership evidence for physically observed active plane bindings.

use aurea_drm::{DrmCrtcId, DrmFramebufferId, DrmPlaneId};
use aurea_kms::{KmsFramebufferAllocationMetadata, KmsPresentationTargetId};

use crate::DisplayOutputId;

/// Active plane binding whose framebuffer is retained by this Display owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayOwnedScanoutFramebufferEvidence {
    pub plane: DrmPlaneId,
    pub crtc: DrmCrtcId,
    pub framebuffer: DrmFramebufferId,
    pub presentation_target: KmsPresentationTargetId,
    pub presentation_target_generation: u64,
    pub allocation_output: DisplayOutputId,
    pub allocation_output_generation: u64,
    pub allocation: KmsFramebufferAllocationMetadata,
}

/// Active plane binding with no matching retained owner record.
///
/// No allocation format, modifier, output or target is inferred for this case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayUnownedScanoutFramebufferObservation {
    pub plane: DrmPlaneId,
    pub crtc: DrmCrtcId,
    pub framebuffer: DrmFramebufferId,
}

/// Correlated active plane observations from one device generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayScanoutFramebufferObservation {
    device_generation: u64,
    owned: Vec<DisplayOwnedScanoutFramebufferEvidence>,
    unowned: Vec<DisplayUnownedScanoutFramebufferObservation>,
}

impl DisplayScanoutFramebufferObservation {
    pub(crate) fn new(
        device_generation: u64,
        owned: Vec<DisplayOwnedScanoutFramebufferEvidence>,
        unowned: Vec<DisplayUnownedScanoutFramebufferObservation>,
    ) -> Self {
        Self {
            device_generation,
            owned,
            unowned,
        }
    }

    pub const fn device_generation(&self) -> u64 {
        self.device_generation
    }
    pub fn owned(&self) -> &[DisplayOwnedScanoutFramebufferEvidence] {
        &self.owned
    }
    pub fn unowned(&self) -> &[DisplayUnownedScanoutFramebufferObservation] {
        &self.unowned
    }
}
