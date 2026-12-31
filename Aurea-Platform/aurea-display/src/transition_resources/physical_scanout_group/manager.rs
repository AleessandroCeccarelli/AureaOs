// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinator for membership-independent physical scanout resource ownership.

use super::resources::{
    DisplayPreparedPhysicalScanoutGroup,
    DisplayPreparedPhysicalScanoutGroupError,
};
use super::errors::{
    DisplayPhysicalScanoutGroupBatchBindingError,
    DisplayPhysicalScanoutGroupBindingError,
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

    /// Binds every newly prepared physical owner to its unique published
    /// membership while preserving all not-yet-transferred owners on failure.
    ///
    /// The replacement slice is borrowed, so the complete membership batch
    /// remains available to the caller for recovery or retry.
    pub fn bind_published_membership_batch(
        transition: DisplayTransitionIdentity,
        physical_groups: Vec<DisplayPreparedPhysicalScanoutGroup>,
        replacements: &[crate::DisplayScanoutGroupMembershipReplacement],
    ) -> Result<
        Vec<crate::DisplayPreparedKmsScanoutGroup>,
        (
            DisplayPhysicalScanoutGroupBatchBindingError,
            Vec<crate::DisplayPreparedKmsScanoutGroup>,
            Vec<DisplayPreparedPhysicalScanoutGroup>,
        ),
    > {
        use std::collections::HashSet;

        let mut seen = HashSet::with_capacity(physical_groups.len());
        let mut validation_error = None;
        for physical in &physical_groups {
            if physical.transition() != transition {
                validation_error = Some(
                    DisplayPhysicalScanoutGroupBatchBindingError::TransitionMismatch,
                );
                break;
            }
            if !seen.insert(physical.group()) {
                validation_error = Some(
                    DisplayPhysicalScanoutGroupBatchBindingError::DuplicatePhysicalGroup,
                );
                break;
            }
        }
        if let Some(error) = validation_error {
            return Err((error, Vec::new(), physical_groups));
        }

        let mut pending = physical_groups.into_iter();
        let mut bound = Vec::new();
        while let Some(physical) = pending.next() {
            match Self::bind_matching_published_membership(physical, replacements) {
                Ok(group) => bound.push(group),
                Err((error, physical)) => {
                    let mut unbound = Vec::with_capacity(1 + pending.size_hint().0);
                    unbound.push(physical);
                    unbound.extend(pending);
                    return Err((
                        DisplayPhysicalScanoutGroupBatchBindingError::Group(error),
                        bound,
                        unbound,
                    ));
                }
            }
        }
        Ok(bound)
    }

    /// Completes physical binding and validates the exact transition-wide
    /// prepared set in one ownership-preserving operation.
    pub fn prepare_published_group_set(
        transition: &crate::DisplayScanoutGroupTransition,
        physical_groups: Vec<DisplayPreparedPhysicalScanoutGroup>,
        memberships: Vec<crate::DisplayScanoutGroupMembershipReplacement>,
    ) -> Result<
        crate::DisplayPreparedKmsScanoutGroupSet,
        DisplayPhysicalScanoutGroupSetPreparationFailure,
    > {
        let bound = match Self::bind_published_membership_batch(
            transition.identity(),
            physical_groups,
            &memberships,
        ) {
            Ok(groups) => groups,
            Err((source, bound, unbound)) => {
                return Err(DisplayPhysicalScanoutGroupSetPreparationFailure::Binding {
                    source,
                    bound,
                    unbound,
                    memberships,
                });
            }
        };

        match crate::DisplayPreparedKmsScanoutGroupSet::new(
            transition,
            bound,
            memberships,
        ) {
            Ok(set) => Ok(set),
            Err((source, groups, memberships)) => {
                Err(DisplayPhysicalScanoutGroupSetPreparationFailure::Set {
                    source,
                    groups,
                    memberships,
                })
            }
        }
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

