// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Allocation-prepared, coordinated ownership commit for published resources.

use std::collections::HashSet;

use aurea_kms::{KmsModeBlob, KmsOwnedGbmScanoutFramebuffer};

use crate::{
    DisplayActiveModeOwner, DisplayActiveModeOwnerError, DisplayFramebufferRegistry,
    DisplayFramebufferRegistryError, DisplayTransitionIdentity,
};

use super::DisplayPublishedResourceStaging;

/// A rejected commit retains the complete staged batch for explicit recovery.
#[derive(Debug)]
pub struct DisplayPublishedResourceCommitError {
    failure: DisplayPublishedResourceCommitFailure,
    staging: DisplayPublishedResourceStaging,
}

impl DisplayPublishedResourceCommitError {
    fn new(
        failure: DisplayPublishedResourceCommitFailure,
        staging: DisplayPublishedResourceStaging,
    ) -> Self {
        Self { failure, staging }
    }

    pub const fn failure(&self) -> DisplayPublishedResourceCommitFailure {
        self.failure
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
}

impl std::fmt::Display for DisplayPublishedResourceCommitFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WrongDevice => f.write_str("staged batch belongs to another DRM device"),
            Self::DuplicateFramebuffer(id) => write!(f, "staged batch repeats framebuffer {}", id.raw()),
            Self::FramebufferAlreadyRegistered(id) => write!(f, "framebuffer {} is already registered", id.raw()),
            Self::DuplicateCrtc(id) => write!(f, "staged batch repeats CRTC {}", id.raw()),
            Self::ModeBlobDeviceMismatch(route) => write!(f, "mode blob for connector {} belongs to another device", route.connector.raw()),
            Self::ModeBlobGenerationMismatch(route) => write!(f, "mode blob for connector {} belongs to another device generation", route.connector.raw()),
            Self::FramebufferCapacityReservation => f.write_str("unable to reserve framebuffer registry capacity"),
            Self::ActiveModeCapacityReservation => f.write_str("unable to reserve active and retiring mode capacity"),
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
    active_modes: &mut DisplayActiveModeOwner,
    identity: DisplayTransitionIdentity,
) -> Result<(), DisplayPublishedResourceCommitError> {
    if staging.identity() != identity {
        return Err(DisplayPublishedResourceCommitError::new(
            DisplayPublishedResourceCommitFailure::WrongDevice,
            staging,
        ));
    }

    let mut seen_framebuffers = HashSet::with_capacity(staging.routes().len());
    let mut seen_crtcs = HashSet::with_capacity(staging.routes().len());
    for route in staging.routes() {
        let published = route.published_route();
        let framebuffer = route.framebuffer();
        if !seen_framebuffers.insert(framebuffer) {
            return Err(DisplayPublishedResourceCommitError::new(
                DisplayPublishedResourceCommitFailure::DuplicateFramebuffer(framebuffer),
                staging,
            ));
        }
        if framebuffers.get(identity.device(), framebuffer).is_some() {
            return Err(DisplayPublishedResourceCommitError::new(
                DisplayPublishedResourceCommitFailure::FramebufferAlreadyRegistered(framebuffer),
                staging,
            ));
        }
        if !seen_crtcs.insert(route.route().crtc) {
            return Err(DisplayPublishedResourceCommitError::new(
                DisplayPublishedResourceCommitFailure::DuplicateCrtc(route.route().crtc),
                staging,
            ));
        }
        let blob: &KmsModeBlob = route.mode_blob();
        if blob.device_identity() != identity.device() {
            return Err(DisplayPublishedResourceCommitError::new(
                DisplayPublishedResourceCommitFailure::ModeBlobDeviceMismatch(route.route()),
                staging,
            ));
        }
        if blob.device_generation() != identity.device_generation() {
            return Err(DisplayPublishedResourceCommitError::new(
                DisplayPublishedResourceCommitFailure::ModeBlobGenerationMismatch(route.route()),
                staging,
            ));
        }
        if published.route().device != identity.device() {
            return Err(DisplayPublishedResourceCommitError::new(
                DisplayPublishedResourceCommitFailure::WrongDevice,
                staging,
            ));
        }
    }

    if framebuffers.reserve_batch_capacity(staging.routes().len()).is_err() {
        return Err(DisplayPublishedResourceCommitError::new(
            DisplayPublishedResourceCommitFailure::FramebufferCapacityReservation,
            staging,
        ));
    }
    if active_modes.reserve_batch_capacity(staging.routes().len()).is_err() {
        return Err(DisplayPublishedResourceCommitError::new(
            DisplayPublishedResourceCommitFailure::ActiveModeCapacityReservation,
            staging,
        ));
    }

    let mut framebuffer_entries = Vec::with_capacity(staging.routes().len());
    let mut mode_entries = Vec::with_capacity(staging.routes().len());
    for route in staging.into_routes() {
        let (published, _plane, framebuffer, framebuffer_guard, mode_blob) = route.into_parts();
        framebuffer_entries.push((
            identity.device(),
            framebuffer,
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
    Ok(())
}
