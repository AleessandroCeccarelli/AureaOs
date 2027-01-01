// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Allocation-prepared, coordinated ownership commit for published resources.

use std::collections::HashSet;

use aurea_kms::{
    DrmDeviceLifecycle, DrmDeviceResource, KmsModeBlob, KmsOwnedGbmScanoutFramebuffer,
};

use crate::{
    DisplayActiveModeOwner, DisplayFramebufferRegistry, DisplayScanoutGroupRegistry,
    DisplayScanoutGroupRegistryPreparedBatch, DisplayTransitionIdentity,
};

use super::DisplayPublishedResourceStaging;

/// A rejected commit retains the complete staged batch for explicit recovery.
#[derive(Debug)]
pub struct DisplayPublishedResourceCommitError {
    failure: DisplayPublishedResourceCommitFailure,
    staging: DisplayPublishedResourceStaging,
    /// Number of framebuffer leases still admitted when atomic rollback failed.
    /// Zero for every other commit failure.
    pending_framebuffer_leases: usize,
}

impl DisplayPublishedResourceCommitError {
    fn new(
        failure: DisplayPublishedResourceCommitFailure,
        staging: DisplayPublishedResourceStaging,
    ) -> Self {
        Self {
            failure,
            staging,
            pending_framebuffer_leases: 0,
        }
    }

    fn with_pending_framebuffer_leases(
        failure: DisplayPublishedResourceCommitFailure,
        staging: DisplayPublishedResourceStaging,
        pending_framebuffer_leases: usize,
    ) -> Self {
        Self {
            failure,
            staging,
            pending_framebuffer_leases,
        }
    }

    pub const fn failure(&self) -> DisplayPublishedResourceCommitFailure {
        self.failure
    }

    pub fn pending_framebuffer_leases(&self) -> usize {
        self.pending_framebuffer_leases
    }

    /// Transfers the staged resources and any lifecycle lease debt to the
    /// Display recovery owner. The lease count is non-zero only when the
    /// atomic pre-commit rollback itself failed.
    pub fn into_recovery_parts(self) -> (DisplayPublishedResourceStaging, usize) {
        (self.staging, self.pending_framebuffer_leases)
    }

    pub fn into_staging(self) -> DisplayPublishedResourceStaging {
        self.staging
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPublishedResourceCommitFailure {
    WrongDevice,
    DuplicateFramebuffer(aurea_drm::DrmFramebufferId),
    FramebufferAlreadyRegistered(aurea_drm::DrmFramebufferId),
    DuplicateCrtc(aurea_drm::DrmCrtcId),
    ModeBlobDeviceMismatch(crate::DisplayTargetRoute),
    ModeBlobGenerationMismatch(crate::DisplayTargetRoute),
    FramebufferCapacityReservation,
    ActiveModeCapacityReservation,
    CommitBufferCapacityReservation,
    ScanoutMembershipChanged(crate::DisplayScanoutGroupRegistryError),
    FramebufferLeaseAdmission,
    FramebufferLeaseRollback,
}

impl std::fmt::Display for DisplayPublishedResourceCommitFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WrongDevice => f.write_str("staged batch belongs to another DRM device"),
            Self::DuplicateFramebuffer(id) => {
                write!(f, "staged batch repeats framebuffer {}", id.raw())
            }
            Self::FramebufferAlreadyRegistered(id) => {
                write!(f, "framebuffer {} is already registered", id.raw())
            }
            Self::DuplicateCrtc(id) => write!(f, "staged batch repeats CRTC {}", id.raw()),
            Self::ModeBlobDeviceMismatch(route) => write!(
                f,
                "mode blob for connector {} belongs to another device",
                route.connector.raw()
            ),
            Self::ModeBlobGenerationMismatch(route) => write!(
                f,
                "mode blob for connector {} belongs to another device generation",
                route.connector.raw()
            ),
            Self::FramebufferCapacityReservation => {
                f.write_str("unable to reserve framebuffer registry capacity")
            }
            Self::ActiveModeCapacityReservation => {
                f.write_str("unable to reserve active and retiring mode capacity")
            }
            Self::CommitBufferCapacityReservation => {
                f.write_str("unable to reserve temporary ownership transfer buffers")
            }
            Self::ScanoutMembershipChanged(error) => {
                write!(f, "prepared scanout membership batch became stale: {error}")
            }
            Self::FramebufferLeaseRollback => f.write_str("framebuffer publication failed and acquired lifecycle leases could not be rolled back"),
            Self::FramebufferLeaseAdmission => {
                f.write_str("unable to admit framebuffer lifecycle leases for the published batch")
            }
        }
    }
}

impl std::error::Error for DisplayPublishedResourceCommitFailure {}

/// Commits both resource owners as one serialized operation.
///
/// Every identity and uniqueness condition is checked before either owner is
/// mutated. Both collections reserve their required capacity first. Once the
/// first insertion occurs, the remaining operations contain no fallible
/// validation or capacity growth; old active mode blobs move to retirement.
pub fn commit(
    staging: DisplayPublishedResourceStaging,
    framebuffers: &mut DisplayFramebufferRegistry<KmsOwnedGbmScanoutFramebuffer>,
    lifecycle: &mut DrmDeviceLifecycle,
    active_modes: &mut DisplayActiveModeOwner,
    identity: DisplayTransitionIdentity,
    scanout_groups: &mut DisplayScanoutGroupRegistry,
    prepared_memberships: DisplayScanoutGroupRegistryPreparedBatch,
) -> Result<(), DisplayPublishedResourceCommitError> {
    if staging.identity() != identity {
        return Err(DisplayPublishedResourceCommitError::new(
            DisplayPublishedResourceCommitFailure::WrongDevice,
            staging,
        ));
    }
    if let Err(error) = scanout_groups.validate_prepared_memberships_batch(&prepared_memberships) {
        return Err(DisplayPublishedResourceCommitError::new(
            DisplayPublishedResourceCommitFailure::ScanoutMembershipChanged(error),
            staging,
        ));
    }

    let mut seen_framebuffers = HashSet::with_capacity(staging.routes().len());
    let mut seen_crtcs = HashSet::with_capacity(staging.routes().len());
    let mut validation_failure = None;
    for route in staging.routes() {
        let published = route.published_route();
        let framebuffer = route.framebuffer();
        if !seen_framebuffers.insert(framebuffer) {
            validation_failure = Some(DisplayPublishedResourceCommitFailure::DuplicateFramebuffer(
                framebuffer,
            ));
            break;
        }
        if framebuffers.get(identity.device(), framebuffer).is_some() {
            validation_failure = Some(
                DisplayPublishedResourceCommitFailure::FramebufferAlreadyRegistered(framebuffer),
            );
            break;
        }
        if !seen_crtcs.insert(route.route().crtc) {
            validation_failure = Some(DisplayPublishedResourceCommitFailure::DuplicateCrtc(
                route.route().crtc,
            ));
            break;
        }
        let blob = route.mode_blob();
        if blob.device_identity() != identity.device() {
            validation_failure =
                Some(DisplayPublishedResourceCommitFailure::ModeBlobDeviceMismatch(route.route()));
            break;
        }
        if blob.device_generation() != identity.device_generation() {
            validation_failure = Some(
                DisplayPublishedResourceCommitFailure::ModeBlobGenerationMismatch(route.route()),
            );
            break;
        }
        if published.route().device != identity.device() {
            validation_failure = Some(DisplayPublishedResourceCommitFailure::WrongDevice);
            break;
        }
    }
    if let Some(failure) = validation_failure {
        return Err(DisplayPublishedResourceCommitError::new(failure, staging));
    }

    let mut framebuffer_entries = Vec::new();
    let mut mode_entries = Vec::new();
    if framebuffer_entries
        .try_reserve(staging.routes().len())
        .is_err()
        || mode_entries.try_reserve(staging.routes().len()).is_err()
    {
        return Err(DisplayPublishedResourceCommitError::new(
            DisplayPublishedResourceCommitFailure::CommitBufferCapacityReservation,
            staging,
        ));
    }
    if framebuffers
        .reserve_batch_capacity(staging.routes().len())
        .is_err()
    {
        return Err(DisplayPublishedResourceCommitError::new(
            DisplayPublishedResourceCommitFailure::FramebufferCapacityReservation,
            staging,
        ));
    }
    if active_modes
        .reserve_batch_capacity(staging.routes().len())
        .is_err()
    {
        return Err(DisplayPublishedResourceCommitError::new(
            DisplayPublishedResourceCommitFailure::ActiveModeCapacityReservation,
            staging,
        ));
    }
    // Admit one lifecycle lease per concrete framebuffer guard before the
    // ownership commit. If admission fails, undo only the leases acquired in
    // this pre-commit phase and return the untouched staging bundle.
    let mut admitted_leases = 0usize;
    while admitted_leases < staging.routes().len() {
        if lifecycle.acquire(DrmDeviceResource::Framebuffer).is_err() {
            if lifecycle
                .release_many(DrmDeviceResource::Framebuffer, admitted_leases)
                .is_err()
            {
                return Err(
                    DisplayPublishedResourceCommitError::with_pending_framebuffer_leases(
                        DisplayPublishedResourceCommitFailure::FramebufferLeaseRollback,
                        staging,
                        admitted_leases,
                    ),
                );
            }
            return Err(DisplayPublishedResourceCommitError::new(
                DisplayPublishedResourceCommitFailure::FramebufferLeaseAdmission,
                staging,
            ));
        }
        admitted_leases += 1;
    }

    for route in staging.into_routes() {
        let (published, _plane, framebuffer, framebuffer_guard, mode_blob) = route.into_parts();
        framebuffer_entries.push((
            identity.device(),
            framebuffer,
            identity.device_generation(),
            published.presentation_target(),
            published.presentation_target_generation(),
            published.output(),
            published.output_generation(),
            framebuffer_guard,
        ));
        mode_entries.push((published.route(), mode_blob));
    }

    framebuffers.insert_prevalidated_batch(framebuffer_entries);
    active_modes.replace_prevalidated_batch(identity, mode_entries);
    let _previous_memberships =
        scanout_groups.commit_prepared_memberships_batch(prepared_memberships);
    Ok(())
}
