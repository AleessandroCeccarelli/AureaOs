// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinator for membership-independent physical scanout resource ownership.

use super::resources::{
    DisplayPreparedPhysicalScanoutGroup,
    DisplayPreparedPhysicalScanoutGroupError,
};
use crate::{
    DisplayPreparedKmsFramebuffer, DisplayScanoutGroupIdentity, DisplayTransitionIdentity,
};
use aurea_drm::{DrmConnectorId, DrmDisplayMode, DrmNativeModeSelection};
use aurea_kms::KmsValidatedModeBlobGroup;

/// Coordinates the physical preparation boundary before logical publication.
pub struct DisplayPhysicalScanoutGroupManager;

impl DisplayPhysicalScanoutGroupManager {
    /// Completes a prepared physical owner with the exact logical membership
    /// after published output IDs and generations are available.
    pub fn bind_published_membership(
        physical: DisplayPreparedPhysicalScanoutGroup,
        membership: crate::DisplayScanoutGroupMembership,
    ) -> Result<
        crate::DisplayPreparedKmsScanoutGroup,
        (
            DisplayPreparedPhysicalScanoutGroupError,
            DisplayPreparedPhysicalScanoutGroup,
        ),
    > {
        physical.bind_membership(membership)
    }

    pub fn own_prepared_resources(
        transition: DisplayTransitionIdentity,
        group: DisplayScanoutGroupIdentity,
        mode: DrmDisplayMode,
        clone_group: Option<u64>,
        connectors: &[DrmConnectorId],
        framebuffer: DisplayPreparedKmsFramebuffer,
        mode_blob_group: KmsValidatedModeBlobGroup,
        selections: &[DrmNativeModeSelection],
    ) -> Result<
        DisplayPreparedPhysicalScanoutGroup,
        (
            DisplayPreparedPhysicalScanoutGroupError,
            DisplayPreparedKmsFramebuffer,
            KmsValidatedModeBlobGroup,
        ),
    > {
        DisplayPreparedPhysicalScanoutGroup::new(
            transition,
            group,
            mode,
            clone_group,
            connectors,
            framebuffer,
            mode_blob_group,
            selections,
        )
    }
}
