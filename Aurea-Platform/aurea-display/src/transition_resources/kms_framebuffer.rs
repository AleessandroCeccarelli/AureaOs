// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Concrete GBM/KMS framebuffer ownership for a prepared Display route.

use std::os::fd::AsFd;

use aurea_drm::DrmFramebufferId;
use aurea_kms::{KmsPlanarFramebuffer, LinuxDrmDevice};
use gbm::BufferObject;

/// One registered scanout framebuffer retained during route preparation.
///
/// The guard borrows the exact session-backed DRM device used for ADDFB2 and
/// owns the GBM allocation. It must remain alive through submission and scanout
/// retirement. An unsubmitted package must be explicitly destroyed with
/// `try_destroy`; callers must retain the returned guard if destruction fails.
pub struct DisplayPreparedKmsFramebuffer<'device, F: AsFd> {
    framebuffer: DrmFramebufferId,
    guard: KmsPlanarFramebuffer<'device, LinuxDrmDevice<F>, BufferObject<()>>,
}

impl<'device, F: AsFd> DisplayPreparedKmsFramebuffer<'device, F> {
    /// Takes ownership of a live framebuffer guard and captures its kernel ID.
    pub fn new(
        guard: KmsPlanarFramebuffer<'device, LinuxDrmDevice<F>, BufferObject<()>>,
    ) -> Self {
        let framebuffer = DrmFramebufferId::new(u32::from(guard.handle()));
        Self { framebuffer, guard }
    }

    pub const fn framebuffer(&self) -> DrmFramebufferId {
        self.framebuffer
    }

    pub fn guard(&self) -> &KmsPlanarFramebuffer<'device, LinuxDrmDevice<F>, BufferObject<()>> {
        &self.guard
    }

    pub fn into_parts(
        self,
    ) -> (
        DrmFramebufferId,
        KmsPlanarFramebuffer<'device, LinuxDrmDevice<F>, BufferObject<()>>,
    ) {
        (self.framebuffer, self.guard)
    }
}
