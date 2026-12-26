// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Concrete GBM/KMS framebuffer ownership for a prepared Display route.

use std::os::fd::AsFd;

use aurea_drm::DrmFramebufferId;
use aurea_kms::KmsGbmScanoutFramebuffer;

/// One registered scanout framebuffer retained during route preparation.
///
/// The guard borrows the exact session-backed DRM device used for ADDFB2 and
/// owns the GBM allocation. It must remain alive through submission and scanout
/// retirement. An unsubmitted package must be explicitly destroyed with
/// `try_destroy`; callers must retain the returned guard if destruction fails.
pub struct DisplayPreparedKmsFramebuffer<'device, F: AsFd> {
    framebuffer: DrmFramebufferId,
    guard: KmsGbmScanoutFramebuffer<'device, F>,
}



/// Per-device convenience boundary that validates and transfers the complete
/// GBM/KMS framebuffer set directly into the active transition slot.
impl<'device, F: AsFd, G>
    DisplayDeviceRuntime<DisplayPreparedKmsFramebuffer<'device, F>, G>
{
    pub fn mark_transition_kms_framebuffers_prepared(
        &mut self,
        identity: DisplayTransitionIdentity,
        plan: &DisplayRouteTransitionPlan,
        framebuffers: Vec<(
            DisplayTargetRoute,
            DisplayPreparedKmsFramebuffer<'device, F>,
        )>,
    ) -> Result<(), DisplayDeviceError> {
        let resources = DisplayPreparedResources::from_kms_framebuffers(
            identity, plan, framebuffers,
        ).map_err(DisplayDeviceError::PreparedResources)?;
        self.mark_transition_prepared(identity, resources)
    }
}

/// Binds a complete set of already allocated GBM/KMS framebuffers to the
/// exact additions and reconfigurations in one immutable transition plan.
///
/// Allocation policy remains with the KMS/resource owner. This adapter only
/// transfers ownership into the validated Display preparation bundle; it
/// does not submit a request, publish a route or change scanout.
impl<'device, F: AsFd>
    DisplayPreparedResources<DisplayPreparedKmsFramebuffer<'device, F>>
{
    pub fn from_kms_framebuffers(
        identity: DisplayTransitionIdentity,
        plan: &DisplayRouteTransitionPlan,
        framebuffers: Vec<(
            DisplayTargetRoute,
            DisplayPreparedKmsFramebuffer<'device, F>,
        )>,
    ) -> Result<Self, DisplayPreparedResourcesError> {
        let resources = framebuffers
            .into_iter()
            .map(|(route, framebuffer)| {
                DisplayPreparedOutputResource::new(route, framebuffer)
            })
            .collect();

        Self::new(identity, plan, resources)
    }
}

impl<'device, F: AsFd> DisplayPreparedKmsFramebuffer<'device, F> {
    /// Takes ownership of a live framebuffer guard and captures its kernel ID.
    pub fn new(
        guard: KmsGbmScanoutFramebuffer<'device, F>,
    ) -> Self {
        let framebuffer = DrmFramebufferId::new(u32::from(guard.handle()));
        Self { framebuffer, guard }
    }

    pub const fn framebuffer(&self) -> DrmFramebufferId {
        self.framebuffer
    }

    pub fn guard(&self) -> &KmsGbmScanoutFramebuffer<'device, F> {
        &self.guard
    }

    pub fn into_parts(
        self,
    ) -> (
        DrmFramebufferId,
        KmsGbmScanoutFramebuffer<'device, F>,
    ) {
        (self.framebuffer, self.guard)
    }
}
