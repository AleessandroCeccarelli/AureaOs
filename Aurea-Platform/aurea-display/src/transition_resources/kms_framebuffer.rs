// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Concrete GBM/KMS framebuffer ownership for a prepared Display route.

use aurea_drm::DrmFramebufferId;
use aurea_kms::{
    KmsCpuFrame, KmsFrameUploadError, KmsFrameUploadManager, KmsOwnedGbmScanoutFramebuffer,
};

use crate::{
    DisplayDeviceError, DisplayDeviceRuntime, DisplayPreparedOutputResource,
    DisplayPreparedResources, DisplayPreparedResourcesError, DisplayRouteTransitionPlan,
    DisplayTargetRoute, DisplayTransitionIdentity,
};

/// One registered scanout framebuffer retained during route preparation.
///
/// The guard owns both the GBM allocation and a duplicate of the exact
/// Session-admitted DRM descriptor used for ADDFB2. It is independent of the
/// lifetime of Desktop's primary DRM wrapper. Callers must retain a failed
/// destruction guard until framebuffer removal succeeds or a fail-closed
/// device teardown explicitly accounts for it.
pub struct DisplayPreparedKmsFramebuffer {
    plane: aurea_drm::DrmPlaneId,
    framebuffer: DrmFramebufferId,
    guard: KmsOwnedGbmScanoutFramebuffer,
}

/// Per-device convenience boundary that validates and transfers the complete
/// GBM/KMS framebuffer set directly into the active transition slot.
impl<G> DisplayDeviceRuntime<DisplayPreparedKmsFramebuffer, G> {
    pub fn mark_transition_kms_framebuffers_prepared(
        &mut self,
        identity: DisplayTransitionIdentity,
        plan: &DisplayRouteTransitionPlan,
        framebuffers: Vec<(DisplayTargetRoute, DisplayPreparedKmsFramebuffer)>,
    ) -> Result<(), DisplayDeviceError> {
        let resources =
            DisplayPreparedResources::from_kms_framebuffers(identity, plan, framebuffers)
                .map_err(DisplayDeviceError::PreparedResources)?;
        self.mark_transition_prepared(identity, resources)
    }
}

/// Binds a complete set of already allocated GBM/KMS framebuffers to the
/// exact additions and reconfigurations in one immutable transition plan.
impl DisplayPreparedResources<DisplayPreparedKmsFramebuffer> {
    pub fn from_kms_framebuffers(
        identity: DisplayTransitionIdentity,
        plan: &DisplayRouteTransitionPlan,
        framebuffers: Vec<(DisplayTargetRoute, DisplayPreparedKmsFramebuffer)>,
    ) -> Result<Self, DisplayPreparedResourcesError> {
        let resources = framebuffers
            .into_iter()
            .map(|(route, framebuffer)| DisplayPreparedOutputResource::new(route, framebuffer))
            .collect();
        Self::new(identity, plan, resources)
    }
}

impl DisplayPreparedKmsFramebuffer {
    /// Takes ownership of a live framebuffer guard and captures its kernel ID.
    pub fn new(plane: aurea_drm::DrmPlaneId, guard: KmsOwnedGbmScanoutFramebuffer) -> Self {
        let framebuffer = DrmFramebufferId::new(u32::from(guard.handle()));
        Self {
            plane,
            framebuffer,
            guard,
        }
    }

    pub(crate) fn from_parts(
        plane: aurea_drm::DrmPlaneId,
        framebuffer: DrmFramebufferId,
        guard: KmsOwnedGbmScanoutFramebuffer,
    ) -> Self {
        Self {
            plane,
            framebuffer,
            guard,
        }
    }

    pub const fn plane(&self) -> aurea_drm::DrmPlaneId {
        self.plane
    }

    pub const fn framebuffer(&self) -> DrmFramebufferId {
        self.framebuffer
    }

    pub fn guard(&self) -> &KmsOwnedGbmScanoutFramebuffer {
        &self.guard
    }

    /// Copies a CPU-rendered frame while this framebuffer is still a prepared
    /// resource and has not been published to KMS for scanout.
    pub fn upload_cpu_frame(&mut self, frame: KmsCpuFrame<'_>) -> Result<(), KmsFrameUploadError> {
        KmsFrameUploadManager.upload_bgra8888(&mut self.guard, frame)
    }

    /// Returns allocation metadata captured when this GBM buffer was registered.
    pub fn allocation_metadata(&self) -> aurea_kms::KmsFramebufferAllocationMetadata {
        self.guard.allocation()
    }

    pub fn into_parts(
        self,
    ) -> (
        aurea_drm::DrmPlaneId,
        DrmFramebufferId,
        KmsOwnedGbmScanoutFramebuffer,
    ) {
        (self.plane, self.framebuffer, self.guard)
    }
}

impl std::fmt::Debug for DisplayPreparedKmsFramebuffer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DisplayPreparedKmsFramebuffer")
            .field("plane", &self.plane)
            .field("framebuffer", &self.framebuffer)
            .finish_non_exhaustive()
    }
}
