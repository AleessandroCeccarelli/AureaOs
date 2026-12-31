// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit recovery owner for rejected group-aware publication resources.

use aurea_drm::{DrmCrtcId, DrmFramebufferId};
use aurea_kms::{
    DrmDeviceLifecycle, DrmDeviceResource, KmsModeBlob, KmsOwnedGbmScanoutFramebuffer,
};

use super::DisplayPublishedScanoutGroupStaging;

/// Retains one physical framebuffer guard and one mode blob per staged CRTC
/// until explicit destruction succeeds. Lease debt is counted per framebuffer.
#[derive(Debug)]
pub struct DisplayPublishedScanoutGroupRecovery {
    framebuffers: Vec<(DrmFramebufferId, KmsOwnedGbmScanoutFramebuffer)>,
    mode_blobs: Vec<(DrmCrtcId, KmsModeBlob)>,
    pending_framebuffer_leases: usize,
}

impl DisplayPublishedScanoutGroupRecovery {
    /// Converts staging without losing ownership. Capacity is reserved before
    /// consuming the staging owner; on failure the original staging is returned.
    pub fn try_from_staging(
        staging: DisplayPublishedScanoutGroupStaging,
        pending_framebuffer_leases: usize,
    ) -> Result<Self, (std::collections::TryReserveError, DisplayPublishedScanoutGroupStaging)> {
        let capacity = staging.groups().len();
        let mut framebuffers = Vec::new();
        if let Err(error) = framebuffers.try_reserve_exact(capacity) {
            return Err((error, staging));
        }
        let mut mode_blobs = Vec::new();
        if let Err(error) = mode_blobs.try_reserve_exact(capacity) {
            return Err((error, staging));
        }

        let (_, groups, _) = staging.into_parts();
        for group in groups {
            let (membership, _, _, _, _, framebuffer, mut mode_blob_group) = group.into_parts();
            let (_, framebuffer_id, guard) = framebuffer.into_parts();
            let blob = mode_blob_group
                .take_blob()
                .expect("validated staged scanout mode blob disappeared during recovery transfer");
            framebuffers.push((framebuffer_id, guard));
            mode_blobs.push((membership.crtc(), blob));
        }

        Ok(Self {
            framebuffers,
            mode_blobs,
            pending_framebuffer_leases,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.framebuffers.is_empty()
            && self.mode_blobs.is_empty()
            && self.pending_framebuffer_leases == 0
    }

    pub fn pending_framebuffer_lease_count(&self) -> usize {
        self.pending_framebuffer_leases
    }

    /// Retries destruction without dropping a guard after a failed kernel
    /// removal. Lease debt is released only after every framebuffer is gone.
    pub fn retry(
        &mut self,
        lifecycle: &mut DrmDeviceLifecycle,
    ) -> Result<(), DisplayPublishedScanoutGroupRecoveryError> {
        let mut framebuffer_error = false;
        let framebuffer_attempts = self.framebuffers.len();
        for _ in 0..framebuffer_attempts {
            if let Some((id, guard)) = self.framebuffers.pop() {
                if let Err(error) = guard.try_destroy() {
                    self.framebuffers.push((id, error.into_guard()));
                    framebuffer_error = true;
                }
            }
        }
        self.framebuffers.reverse();

        let mut mode_error = false;
        let mode_attempts = self.mode_blobs.len();
        for _ in 0..mode_attempts {
            if let Some((crtc, blob)) = self.mode_blobs.pop() {
                if let Err(error) = blob.try_destroy() {
                    self.mode_blobs.push((crtc, error.into_guard()));
                    mode_error = true;
                }
            }
        }
        self.mode_blobs.reverse();

        if !framebuffer_error && self.framebuffers.is_empty() && self.pending_framebuffer_leases > 0 {
            lifecycle
                .release_many(DrmDeviceResource::Framebuffer, self.pending_framebuffer_leases)
                .map_err(DisplayPublishedScanoutGroupRecoveryError::LeaseRelease)?;
            self.pending_framebuffer_leases = 0;
        }

        if framebuffer_error || mode_error || !self.is_empty() {
            return Err(DisplayPublishedScanoutGroupRecoveryError::ResourcesPending {
                framebuffers: self.framebuffers.len(),
                mode_blobs: self.mode_blobs.len(),
                framebuffer_leases: self.pending_framebuffer_leases,
            });
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum DisplayPublishedScanoutGroupRecoveryError {
    ResourcesPending {
        framebuffers: usize,
        mode_blobs: usize,
        framebuffer_leases: usize,
    },
    LeaseRelease(aurea_kms::DrmDeviceLifecycleError),
}

impl std::fmt::Display for DisplayPublishedScanoutGroupRecoveryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ResourcesPending { framebuffers, mode_blobs, framebuffer_leases } => write!(
                formatter,
                "group publication recovery remains pending: {framebuffers} framebuffer(s), {mode_blobs} mode blob(s), {framebuffer_leases} framebuffer lease(s)"
            ),
            Self::LeaseRelease(error) => write!(
                formatter,
                "group publication framebuffer lease reconciliation failed: {error}"
            ),
        }
    }
}

impl std::error::Error for DisplayPublishedScanoutGroupRecoveryError {}
