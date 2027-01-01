// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinated publication of one physical framebuffer and mode blob per CRTC.

use std::collections::HashSet;

use aurea_kms::{DrmDeviceLifecycle, DrmDeviceResource, KmsOwnedGbmScanoutFramebuffer};

use crate::{
    DisplayActiveModeOwner, DisplayFramebufferRegistry, DisplayScanoutGroupRegistry,
    DisplayTransitionIdentity,
};

use super::DisplayPublishedScanoutGroupStaging;

/// A rejected group commit retains every staged physical guard for recovery.
pub struct DisplayPublishedScanoutGroupCommitError {
    failure: DisplayPublishedScanoutGroupCommitFailure,
    staging: DisplayPublishedScanoutGroupStaging,
    pending_framebuffer_leases: usize,
}

impl DisplayPublishedScanoutGroupCommitError {
    fn new(
        failure: DisplayPublishedScanoutGroupCommitFailure,
        staging: DisplayPublishedScanoutGroupStaging,
    ) -> Self {
        Self {
            failure,
            staging,
            pending_framebuffer_leases: 0,
        }
    }

    fn with_pending_leases(
        failure: DisplayPublishedScanoutGroupCommitFailure,
        staging: DisplayPublishedScanoutGroupStaging,
        pending_framebuffer_leases: usize,
    ) -> Self {
        Self {
            failure,
            staging,
            pending_framebuffer_leases,
        }
    }

    pub const fn failure(&self) -> DisplayPublishedScanoutGroupCommitFailure {
        self.failure
    }

    pub const fn pending_framebuffer_leases(&self) -> usize {
        self.pending_framebuffer_leases
    }

    pub fn into_recovery_parts(self) -> (DisplayPublishedScanoutGroupStaging, usize) {
        (self.staging, self.pending_framebuffer_leases)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPublishedScanoutGroupCommitFailure {
    WrongDevice,
    DuplicateFramebuffer(aurea_drm::DrmFramebufferId),
    FramebufferAlreadyRegistered(aurea_drm::DrmFramebufferId),
    DuplicateCrtc(aurea_drm::DrmCrtcId),
    DuplicatePlane(aurea_drm::DrmPlaneId),
    ModeBlobMissing(aurea_drm::DrmCrtcId),
    ModeBlobDeviceMismatch(aurea_drm::DrmCrtcId),
    ModeBlobGenerationMismatch(aurea_drm::DrmCrtcId),
    MembershipBatchPreparation(crate::DisplayScanoutGroupRegistryError),
    MembershipBatchStale(crate::DisplayScanoutGroupRegistryError),
    FramebufferCapacityReservation,
    ActiveModeCapacityReservation,
    CommitBufferCapacityReservation,
    FramebufferLeaseAdmission,
    FramebufferLeaseRollback,
}

impl std::fmt::Display for DisplayPublishedScanoutGroupCommitFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WrongDevice => formatter.write_str("staged scanout groups belong to another device"),
            Self::DuplicateFramebuffer(id) => write!(formatter, "staged scanout groups repeat framebuffer {}", id.raw()),
            Self::FramebufferAlreadyRegistered(id) => write!(formatter, "framebuffer {} is already registered", id.raw()),
            Self::DuplicateCrtc(crtc) => write!(formatter, "staged scanout groups repeat CRTC {}", crtc.raw()),
            Self::DuplicatePlane(plane) => write!(formatter, "staged scanout groups repeat primary plane {}", plane.raw()),
            Self::ModeBlobMissing(crtc) => write!(formatter, "staged scanout group for CRTC {} has no mode blob", crtc.raw()),
            Self::ModeBlobDeviceMismatch(crtc) => write!(formatter, "staged mode blob for CRTC {} belongs to another device", crtc.raw()),
            Self::ModeBlobGenerationMismatch(crtc) => write!(formatter, "staged mode blob for CRTC {} belongs to another device generation", crtc.raw()),
            Self::MembershipBatchPreparation(error) => write!(formatter, "unable to prepare the complete scanout membership batch: {error}"),
            Self::MembershipBatchStale(error) => write!(formatter, "scanout membership batch changed before group publication: {error}"),
            Self::FramebufferCapacityReservation => formatter.write_str("unable to reserve framebuffer registry capacity for scanout groups"),
            Self::ActiveModeCapacityReservation => formatter.write_str("unable to reserve active and retiring CRTC mode capacity for scanout groups"),
            Self::CommitBufferCapacityReservation => formatter.write_str("unable to reserve group publication transfer buffers"),
            Self::FramebufferLeaseAdmission => formatter.write_str("unable to admit one framebuffer lifecycle lease per physical scanout group"),
            Self::FramebufferLeaseRollback => formatter.write_str("group publication failed and framebuffer lifecycle leases could not be rolled back"),
        }
    }
}

impl std::error::Error for DisplayPublishedScanoutGroupCommitFailure {}

impl std::fmt::Debug for DisplayPublishedScanoutGroupCommitError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DisplayPublishedScanoutGroupCommitError")
            .field("failure", &self.failure)
            .field(
                "pending_framebuffer_leases",
                &self.pending_framebuffer_leases,
            )
            .finish_non_exhaustive()
    }
}

/// Commits group-owned resources and complete logical memberships as one
/// serialized operation. One framebuffer lease is admitted per physical group.
pub fn commit(
    staging: DisplayPublishedScanoutGroupStaging,
    framebuffers: &mut DisplayFramebufferRegistry<KmsOwnedGbmScanoutFramebuffer>,
    lifecycle: &mut DrmDeviceLifecycle,
    active_modes: &mut DisplayActiveModeOwner,
    identity: DisplayTransitionIdentity,
    scanout_groups: &mut DisplayScanoutGroupRegistry,
) -> Result<(), DisplayPublishedScanoutGroupCommitError> {
    if staging.identity() != identity {
        return Err(DisplayPublishedScanoutGroupCommitError::new(
            DisplayPublishedScanoutGroupCommitFailure::WrongDevice,
            staging,
        ));
    }

    let mut seen_framebuffers = HashSet::with_capacity(staging.groups().len());
    let mut seen_planes = HashSet::with_capacity(staging.groups().len());
    let mut seen_crtcs = HashSet::with_capacity(staging.groups().len());
    for group in staging.groups() {
        let crtc = group.membership().crtc();
        let framebuffer = group.framebuffer();
        if !seen_planes.insert(group.plane()) {
            return Err(DisplayPublishedScanoutGroupCommitError::new(
                DisplayPublishedScanoutGroupCommitFailure::DuplicatePlane(group.plane()),
                staging,
            ));
        }
        if !seen_framebuffers.insert(framebuffer) {
            return Err(DisplayPublishedScanoutGroupCommitError::new(
                DisplayPublishedScanoutGroupCommitFailure::DuplicateFramebuffer(framebuffer),
                staging,
            ));
        }
        if framebuffers.get(identity.device(), framebuffer).is_some() {
            return Err(DisplayPublishedScanoutGroupCommitError::new(
                DisplayPublishedScanoutGroupCommitFailure::FramebufferAlreadyRegistered(
                    framebuffer,
                ),
                staging,
            ));
        }
        if !seen_crtcs.insert(crtc) {
            return Err(DisplayPublishedScanoutGroupCommitError::new(
                DisplayPublishedScanoutGroupCommitFailure::DuplicateCrtc(crtc),
                staging,
            ));
        }
        let Some(blob) = group.mode_blob() else {
            return Err(DisplayPublishedScanoutGroupCommitError::new(
                DisplayPublishedScanoutGroupCommitFailure::ModeBlobMissing(crtc),
                staging,
            ));
        };
        if blob.device_identity() != identity.device() {
            return Err(DisplayPublishedScanoutGroupCommitError::new(
                DisplayPublishedScanoutGroupCommitFailure::ModeBlobDeviceMismatch(crtc),
                staging,
            ));
        }
        if blob.device_generation() != identity.device_generation() {
            return Err(DisplayPublishedScanoutGroupCommitError::new(
                DisplayPublishedScanoutGroupCommitFailure::ModeBlobGenerationMismatch(crtc),
                staging,
            ));
        }
    }

    let mut replacements = Vec::new();
    if replacements
        .try_reserve_exact(staging.memberships().len())
        .is_err()
    {
        return Err(DisplayPublishedScanoutGroupCommitError::new(
            DisplayPublishedScanoutGroupCommitFailure::CommitBufferCapacityReservation,
            staging,
        ));
    }
    replacements.extend(staging.memberships().iter().cloned());
    let prepared_memberships = match scanout_groups.prepare_memberships_batch(replacements) {
        Ok(prepared) => prepared,
        Err(error) => {
            return Err(DisplayPublishedScanoutGroupCommitError::new(
                DisplayPublishedScanoutGroupCommitFailure::MembershipBatchPreparation(
                    error.failure(),
                ),
                staging,
            ));
        }
    };
    if let Err(error) = scanout_groups.validate_prepared_memberships_batch(&prepared_memberships) {
        return Err(DisplayPublishedScanoutGroupCommitError::new(
            DisplayPublishedScanoutGroupCommitFailure::MembershipBatchStale(error),
            staging,
        ));
    }

    let group_count = staging.groups().len();
    let mut framebuffer_entries = Vec::new();
    let mut mode_entries = Vec::new();
    if framebuffer_entries.try_reserve_exact(group_count).is_err()
        || mode_entries.try_reserve_exact(group_count).is_err()
    {
        return Err(DisplayPublishedScanoutGroupCommitError::new(
            DisplayPublishedScanoutGroupCommitFailure::CommitBufferCapacityReservation,
            staging,
        ));
    }
    if framebuffers.reserve_batch_capacity(group_count).is_err() {
        return Err(DisplayPublishedScanoutGroupCommitError::new(
            DisplayPublishedScanoutGroupCommitFailure::FramebufferCapacityReservation,
            staging,
        ));
    }
    if active_modes.reserve_batch_capacity(group_count).is_err() {
        return Err(DisplayPublishedScanoutGroupCommitError::new(
            DisplayPublishedScanoutGroupCommitFailure::ActiveModeCapacityReservation,
            staging,
        ));
    }

    let mut admitted_leases = 0usize;
    while admitted_leases < group_count {
        if lifecycle.acquire(DrmDeviceResource::Framebuffer).is_err() {
            if lifecycle
                .release_many(DrmDeviceResource::Framebuffer, admitted_leases)
                .is_err()
            {
                return Err(
                    DisplayPublishedScanoutGroupCommitError::with_pending_leases(
                        DisplayPublishedScanoutGroupCommitFailure::FramebufferLeaseRollback,
                        staging,
                        admitted_leases,
                    ),
                );
            }
            return Err(DisplayPublishedScanoutGroupCommitError::new(
                DisplayPublishedScanoutGroupCommitFailure::FramebufferLeaseAdmission,
                staging,
            ));
        }
        admitted_leases += 1;
    }

    let (_, groups, _) = staging.into_parts();
    for group in groups {
        let (
            membership,
            target,
            target_generation,
            output,
            output_generation,
            framebuffer,
            mut mode_blob_group,
        ) = group.into_parts();
        let (plane, framebuffer_id, guard) = framebuffer.into_parts();
        let blob = mode_blob_group
            .take_blob()
            .expect("validated staged scanout mode blob disappeared");
        framebuffer_entries.push((
            identity.device(),
            framebuffer_id,
            identity.device_generation(),
            target,
            target_generation,
            output,
            output_generation,
            guard,
        ));
        mode_entries.push((membership.crtc(), blob));
        let _ = plane;
    }

    framebuffers.insert_prevalidated_batch(framebuffer_entries);
    active_modes.replace_prevalidated_group_batch(identity, mode_entries);
    let _previous_memberships =
        scanout_groups.commit_prepared_memberships_batch(prepared_memberships);
    Ok(())
}

impl std::error::Error for DisplayPublishedScanoutGroupCommitError {}
