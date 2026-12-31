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

    /// Resolves the exact post-publication membership for one physical group.
    ///
    /// The caller supplies the complete replacement batch; this method only
    /// selects the unique replacement for the physical CRTC. The replacement
    /// remains borrowed and the physical resource owner is returned intact on
    /// every selection or binding failure.
    pub fn bind_matching_published_membership(
        physical: DisplayPreparedPhysicalScanoutGroup,
        replacements: &[crate::DisplayScanoutGroupMembershipReplacement],
    ) -> Result<
        crate::DisplayPreparedKmsScanoutGroup,
        (
            DisplayPhysicalScanoutGroupBindingError,
            DisplayPreparedPhysicalScanoutGroup,
        ),
    > {
        let mut matches = replacements
            .iter()
            .filter(|replacement| replacement.next().group() == physical.group());
        let Some(replacement) = matches.next() else {
            return Err((
                DisplayPhysicalScanoutGroupBindingError::MissingMembership,
                physical,
            ));
        };
        if matches.next().is_some() {
            return Err((
                DisplayPhysicalScanoutGroupBindingError::AmbiguousMembership,
                physical,
            ));
        }

        Self::bind_published_membership(physical, replacement.next().clone())
            .map_err(|(error, physical)| {
                (DisplayPhysicalScanoutGroupBindingError::Physical(error), physical)
            })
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

/// Failure while resolving the unique published membership for a physical CRTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPhysicalScanoutGroupBindingError {
    MissingMembership,
    AmbiguousMembership,
    Physical(DisplayPreparedPhysicalScanoutGroupError),
}

impl std::fmt::Display for DisplayPhysicalScanoutGroupBindingError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingMembership => formatter.write_str(
                "no published membership replacement matches the prepared physical CRTC",
            ),
            Self::AmbiguousMembership => formatter.write_str(
                "multiple published membership replacements match the prepared physical CRTC",
            ),
            Self::Physical(error) => write!(formatter, "physical membership binding failed: {error}"),
        }
    }
}

impl std::error::Error for DisplayPhysicalScanoutGroupBindingError {}
