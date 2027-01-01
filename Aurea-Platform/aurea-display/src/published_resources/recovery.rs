// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit owner for resources rejected by published-resource commit.

use aurea_drm::{DrmFramebufferId, DrmPlaneId};
use aurea_kms::{
    DrmDeviceLifecycle, DrmDeviceResource, KmsModeBlob, KmsOwnedGbmScanoutFramebuffer,
};

use crate::{DisplayPublishedResourceStaging, DisplayTargetRoute};

/// Retains every staged guard until explicit destruction succeeds. A non-zero
/// lease debt means commit admitted framebuffer leases but its rollback failed.
#[derive(Debug)]
pub struct DisplayPublishedResourceRecovery {
    framebuffers: Vec<(
        DisplayTargetRoute,
        DrmPlaneId,
        DrmFramebufferId,
        KmsOwnedGbmScanoutFramebuffer,
    )>,
    mode_blobs: Vec<(DisplayTargetRoute, KmsModeBlob)>,
    pending_framebuffer_leases: usize,
}

impl DisplayPublishedResourceRecovery {
    /// Prepares all recovery storage before a transaction extracts any guard.
    pub fn try_new(capacity: usize) -> Result<Self, std::collections::TryReserveError> {
        let mut framebuffers = Vec::new();
        framebuffers.try_reserve_exact(capacity)?;
        let mut mode_blobs = Vec::new();
        mode_blobs.try_reserve_exact(capacity)?;
        Ok(Self {
            framebuffers,
            mode_blobs,
            pending_framebuffer_leases: 0,
        })
    }

    /// Takes unresolved resources from a failed staging attempt without allocating.
    pub fn retain_unresolved(
        &mut self,
        framebuffers: Vec<(
            DisplayTargetRoute,
            DrmPlaneId,
            DrmFramebufferId,
            KmsOwnedGbmScanoutFramebuffer,
        )>,
        mode_blobs: Vec<(DisplayTargetRoute, KmsModeBlob)>,
    ) {
        self.framebuffers = framebuffers;
        self.mode_blobs = mode_blobs;
    }

    /// Takes a complete staged batch using storage reserved before extraction.
    pub fn retain_staging(
        &mut self,
        staging: DisplayPublishedResourceStaging,
        pending_framebuffer_leases: usize,
    ) {
        for route in staging.into_routes() {
            let (published, plane, framebuffer, guard, blob) = route.into_parts();
            self.framebuffers
                .push((published.route(), plane, framebuffer, guard));
            self.mode_blobs.push((published.route(), blob));
        }
        self.pending_framebuffer_leases = pending_framebuffer_leases;
    }

    pub fn from_staging(
        staging: DisplayPublishedResourceStaging,
        pending_framebuffer_leases: usize,
    ) -> Self {
        let mut framebuffers = Vec::with_capacity(staging.routes().len());
        let mut mode_blobs = Vec::with_capacity(staging.routes().len());
        for route in staging.into_routes() {
            let (published, plane, framebuffer, guard, blob) = route.into_parts();
            framebuffers.push((published.route(), plane, framebuffer, guard));
            mode_blobs.push((published.route(), blob));
        }
        Self {
            framebuffers,
            mode_blobs,
            pending_framebuffer_leases,
        }
    }

    pub fn from_unresolved(
        framebuffers: Vec<(
            DisplayTargetRoute,
            DrmPlaneId,
            DrmFramebufferId,
            KmsOwnedGbmScanoutFramebuffer,
        )>,
        mode_blobs: Vec<(DisplayTargetRoute, KmsModeBlob)>,
    ) -> Self {
        Self {
            framebuffers,
            mode_blobs,
            pending_framebuffer_leases: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.framebuffers.is_empty()
            && self.mode_blobs.is_empty()
            && self.pending_framebuffer_leases == 0
    }

    /// Returns only leases that were successfully admitted but could not be
    /// rolled back. Staged guards from failures before lease admission do not
    /// contribute to the device lifecycle count.
    pub fn pending_framebuffer_lease_count(&self) -> usize {
        self.pending_framebuffer_leases
    }

    pub fn retry(
        &mut self,
        lifecycle: &mut DrmDeviceLifecycle,
    ) -> Result<(), DisplayPublishedResourceRecoveryError> {
        // Process only the entries present at the start of each pass. A failed
        // destroy is pushed back into the same allocation, so recovery itself
        // cannot lose guards if the allocator is exhausted during teardown.
        let mut framebuffer_error = false;
        let framebuffer_attempts = self.framebuffers.len();
        for _ in 0..framebuffer_attempts {
            if let Some((route, plane, id, guard)) = self.framebuffers.pop() {
                if let Err(error) = guard.try_destroy() {
                    self.framebuffers
                        .push((route, plane, id, error.into_guard()));
                    framebuffer_error = true;
                }
            }
        }
        self.framebuffers.reverse();

        let mut mode_error = false;
        let mode_attempts = self.mode_blobs.len();
        for _ in 0..mode_attempts {
            if let Some((route, blob)) = self.mode_blobs.pop() {
                if let Err(error) = blob.try_destroy() {
                    self.mode_blobs.push((route, error.into_guard()));
                    mode_error = true;
                }
            }
        }
        self.mode_blobs.reverse();

        if !framebuffer_error && self.framebuffers.is_empty() && self.pending_framebuffer_leases > 0
        {
            lifecycle
                .release_many(
                    DrmDeviceResource::Framebuffer,
                    self.pending_framebuffer_leases,
                )
                .map_err(DisplayPublishedResourceRecoveryError::LeaseRelease)?;
            self.pending_framebuffer_leases = 0;
        }

        if framebuffer_error || mode_error || !self.is_empty() {
            return Err(DisplayPublishedResourceRecoveryError::ResourcesPending {
                framebuffers: self.framebuffers.len(),
                mode_blobs: self.mode_blobs.len(),
                framebuffer_leases: self.pending_framebuffer_leases,
            });
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum DisplayPublishedResourceRecoveryError {
    CapacityUnavailable(std::collections::TryReserveError),
    ResourcesPending {
        framebuffers: usize,
        mode_blobs: usize,
        framebuffer_leases: usize,
    },
    LeaseRelease(aurea_kms::DrmDeviceLifecycleError),
}

impl std::fmt::Display for DisplayPublishedResourceRecoveryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CapacityUnavailable(error) => write!(
                f,
                "unable to reserve published-resource recovery retry storage: {error}"
            ),
            Self::ResourcesPending {
                framebuffers,
                mode_blobs,
                framebuffer_leases,
            } => write!(
                f,
                "published-resource recovery remains pending: {framebuffers} framebuffer(s), {mode_blobs} mode blob(s), {framebuffer_leases} framebuffer lease(s)"
            ),
            Self::LeaseRelease(error) => write!(
                f,
                "published-resource framebuffer lease reconciliation failed: {error}"
            ),
        }
    }
}

impl std::error::Error for DisplayPublishedResourceRecoveryError {}
