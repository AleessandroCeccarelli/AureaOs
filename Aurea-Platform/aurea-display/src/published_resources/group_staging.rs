// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Group-aware staging for one physical framebuffer and mode blob per CRTC.

use std::collections::HashSet;

use aurea_drm::{DrmFramebufferId, DrmPlaneId};
use aurea_kms::{
    KmsOwnedGbmScanoutFramebuffer, KmsPresentationTargetId, KmsValidatedModeBlobGroup,
};

use crate::{
    DisplayFramebufferRegistry, DisplayOutputId, DisplayOutputRegistry,
    DisplayPreparedKmsScanoutGroup, DisplayPreparedKmsScanoutTransition,
    DisplayScanoutGroupMembership, DisplayScanoutGroupMembershipReplacement,
    DisplayTransitionIdentity,
};

/// One physical resource owner validated against every logical member of a CRTC.
pub struct DisplayStagedPublishedScanoutGroup {
    membership: DisplayScanoutGroupMembership,
    presentation_target: KmsPresentationTargetId,
    presentation_target_generation: u64,
    allocation_output: DisplayOutputId,
    allocation_output_generation: u64,
    framebuffer: crate::DisplayPreparedKmsFramebuffer,
    mode_blob_group: KmsValidatedModeBlobGroup,
}

impl DisplayStagedPublishedScanoutGroup {
    pub fn membership(&self) -> &DisplayScanoutGroupMembership {
        &self.membership
    }

    pub const fn presentation_target(&self) -> KmsPresentationTargetId {
        self.presentation_target
    }

    pub const fn presentation_target_generation(&self) -> u64 {
        self.presentation_target_generation
    }

    pub const fn allocation_output(&self) -> DisplayOutputId {
        self.allocation_output
    }

    pub const fn allocation_output_generation(&self) -> u64 {
        self.allocation_output_generation
    }

    pub const fn plane(&self) -> DrmPlaneId {
        self.framebuffer.plane()
    }

    pub const fn framebuffer(&self) -> DrmFramebufferId {
        self.framebuffer.framebuffer()
    }

    pub fn mode_blob(&self) -> Option<&aurea_kms::KmsModeBlob> {
        self.mode_blob_group.blob()
    }

    pub fn into_parts(
        self,
    ) -> (
        DisplayScanoutGroupMembership,
        KmsPresentationTargetId,
        u64,
        DisplayOutputId,
        u64,
        crate::DisplayPreparedKmsFramebuffer,
        KmsValidatedModeBlobGroup,
    ) {
        (
            self.membership,
            self.presentation_target,
            self.presentation_target_generation,
            self.allocation_output,
            self.allocation_output_generation,
            self.framebuffer,
            self.mode_blob_group,
        )
    }
}

/// Non-clonable staging owner for newly allocated physical scanout groups.
///
/// Membership replacements include retained and membership-only groups; the
/// physical resource list contains only additions and reconfigurations.
pub struct DisplayPublishedScanoutGroupStaging {
    identity: DisplayTransitionIdentity,
    groups: Vec<DisplayStagedPublishedScanoutGroup>,
    memberships: Vec<DisplayScanoutGroupMembershipReplacement>,
}

impl DisplayPublishedScanoutGroupStaging {
    /// Validates all logical members and all physical resources before taking
    /// the first guard from the prepared transition. Every member of a group
    /// must resolve to the same physical presentation target generation.
    pub fn stage(
        prepared: &mut DisplayPreparedKmsScanoutTransition,
        outputs: &DisplayOutputRegistry,
        framebuffers: &DisplayFramebufferRegistry<KmsOwnedGbmScanoutFramebuffer>,
    ) -> Result<Self, DisplayPublishedScanoutGroupStagingError> {
        let identity = prepared.identity();
        let resources = prepared.resources_mut();

        let mut seen_framebuffers = HashSet::with_capacity(resources.groups().len());
        let mut seen_planes = HashSet::with_capacity(resources.groups().len());
        let mut seen_targets = HashSet::with_capacity(resources.memberships().len());
        let mut seen_memberships = HashSet::with_capacity(resources.memberships().len());

        // Validate the complete logical target set, including retained and
        // membership-only groups that intentionally have no new physical owner.
        for replacement in resources.memberships() {
            let membership = replacement.next();
            if membership.transition() != identity
                || membership.group().device() != identity.device()
                || membership.group().device_generation() != identity.device_generation()
                || !seen_memberships.insert(membership.crtc())
            {
                return Err(DisplayPublishedScanoutGroupStagingError::new(
                    DisplayPublishedScanoutGroupStagingFailure::GroupIdentityMismatch,
                ));
            }

            let mut common_target = None;
            for member in membership.members() {
                let output = outputs.get(member.output()).ok_or_else(|| {
                    DisplayPublishedScanoutGroupStagingError::new(
                        DisplayPublishedScanoutGroupStagingFailure::UnknownOutput(member.output()),
                    )
                })?;
                if output.device() != identity.device()
                    || output.connector() != member.connector()
                    || output.crtc() != membership.crtc()
                    || output.generation() != member.output_generation()
                    || output.route().is_some_and(|route| {
                        route.mode != membership.mode()
                            || route.clone_group != membership.clone_group()
                    })
                {
                    return Err(DisplayPublishedScanoutGroupStagingError::new(
                        DisplayPublishedScanoutGroupStagingFailure::OutputMembershipMismatch(
                            member.output(),
                        ),
                    ));
                }
                let target = (
                    output.presentation_target(),
                    output.presentation_target_generation(),
                );
                if common_target.is_some_and(|expected| expected != target) {
                    return Err(DisplayPublishedScanoutGroupStagingError::new(
                        DisplayPublishedScanoutGroupStagingFailure::PresentationTargetMismatch,
                    ));
                }
                common_target = Some(target);
            }
            let (target, _) = common_target.ok_or_else(|| {
                DisplayPublishedScanoutGroupStagingError::new(
                    DisplayPublishedScanoutGroupStagingFailure::EmptyMembership,
                )
            })?;
            if !seen_targets.insert(target.0) {
                return Err(DisplayPublishedScanoutGroupStagingError::new(
                    DisplayPublishedScanoutGroupStagingFailure::DuplicatePresentationTarget(
                        target.0,
                    ),
                ));
            }
        }

        let mut bindings = Vec::new();
        bindings
            .try_reserve_exact(resources.groups().len())
            .map_err(|_| {
                DisplayPublishedScanoutGroupStagingError::new(
                    DisplayPublishedScanoutGroupStagingFailure::CapacityReservation,
                )
            })?;

        for group in resources.groups() {
            validate_group_identity(identity, group)?;
            let membership = group.membership();
            let mut common_target = None;
            let mut allocation_owner = None;

            for member in membership.members() {
                let output = outputs.get(member.output()).ok_or_else(|| {
                    DisplayPublishedScanoutGroupStagingError::new(
                        DisplayPublishedScanoutGroupStagingFailure::UnknownOutput(member.output()),
                    )
                })?;
                if output.device() != identity.device()
                    || output.connector() != member.connector()
                    || output.crtc() != membership.crtc()
                    || output.generation() != member.output_generation()
                    || output.route().is_some_and(|route| {
                        route.mode != membership.mode()
                            || route.clone_group != membership.clone_group()
                    })
                {
                    return Err(DisplayPublishedScanoutGroupStagingError::new(
                        DisplayPublishedScanoutGroupStagingFailure::OutputMembershipMismatch(
                            member.output(),
                        ),
                    ));
                }

                let target = (
                    output.presentation_target(),
                    output.presentation_target_generation(),
                );
                if common_target.is_some_and(|expected| expected != target) {
                    return Err(DisplayPublishedScanoutGroupStagingError::new(
                        DisplayPublishedScanoutGroupStagingFailure::PresentationTargetMismatch,
                    ));
                }
                common_target = Some(target);
                if allocation_owner.is_none() {
                    allocation_owner = Some((member.output(), member.output_generation()));
                }
            }

            let (target, target_generation) = common_target.ok_or_else(|| {
                DisplayPublishedScanoutGroupStagingError::new(
                    DisplayPublishedScanoutGroupStagingFailure::EmptyMembership,
                )
            })?;
            let framebuffer = group.framebuffer().ok_or_else(|| {
                DisplayPublishedScanoutGroupStagingError::new(
                    DisplayPublishedScanoutGroupStagingFailure::FramebufferAlreadyTransferred,
                )
            })?;
            let framebuffer_id = framebuffer.framebuffer();
            if !seen_planes.insert(framebuffer.plane()) {
                return Err(DisplayPublishedScanoutGroupStagingError::new(
                    DisplayPublishedScanoutGroupStagingFailure::DuplicatePlane(framebuffer.plane()),
                ));
            }
            if !seen_framebuffers.insert(framebuffer_id) {
                return Err(DisplayPublishedScanoutGroupStagingError::new(
                    DisplayPublishedScanoutGroupStagingFailure::DuplicateFramebuffer(
                        framebuffer_id,
                    ),
                ));
            }
            if framebuffers
                .get(identity.device(), framebuffer_id)
                .is_some()
            {
                return Err(DisplayPublishedScanoutGroupStagingError::new(
                    DisplayPublishedScanoutGroupStagingFailure::FramebufferAlreadyRegistered(
                        framebuffer_id,
                    ),
                ));
            }

            let blob = group.mode_blob().ok_or_else(|| {
                DisplayPublishedScanoutGroupStagingError::new(
                    DisplayPublishedScanoutGroupStagingFailure::ModeBlobAlreadyTransferred,
                )
            })?;
            if blob.device_identity() != identity.device() {
                return Err(DisplayPublishedScanoutGroupStagingError::new(
                    DisplayPublishedScanoutGroupStagingFailure::ModeBlobDeviceMismatch,
                ));
            }
            if blob.device_generation() != identity.device_generation() {
                return Err(DisplayPublishedScanoutGroupStagingError::new(
                    DisplayPublishedScanoutGroupStagingFailure::ModeBlobGenerationMismatch,
                ));
            }

            let (allocation_output, allocation_output_generation) =
                allocation_owner.ok_or_else(|| {
                    DisplayPublishedScanoutGroupStagingError::new(
                        DisplayPublishedScanoutGroupStagingFailure::EmptyMembership,
                    )
                })?;
            bindings.push((
                membership.clone(),
                target,
                target_generation,
                allocation_output,
                allocation_output_generation,
            ));
        }

        let mut staged = Vec::new();
        staged.try_reserve_exact(bindings.len()).map_err(|_| {
            DisplayPublishedScanoutGroupStagingError::new(
                DisplayPublishedScanoutGroupStagingFailure::CapacityReservation,
            )
        })?;
        let mut memberships = Vec::new();
        memberships
            .try_reserve_exact(resources.memberships().len())
            .map_err(|_| {
                DisplayPublishedScanoutGroupStagingError::new(
                    DisplayPublishedScanoutGroupStagingFailure::CapacityReservation,
                )
            })?;
        memberships.extend(resources.memberships().iter().cloned());

        // All fallible validation and capacity reservation is complete. The
        // mutable borrow is exclusive, so the following takes cannot race.
        for (
            index,
            (membership, target, target_generation, allocation_output, allocation_generation),
        ) in bindings.into_iter().enumerate()
        {
            let group = &mut resources.groups_mut()[index];
            let framebuffer = group
                .take_framebuffer()
                .expect("validated prepared scanout framebuffer disappeared");
            let mode_blob_group = group
                .take_mode_blob_group()
                .expect("validated prepared scanout mode blob disappeared");
            staged.push(DisplayStagedPublishedScanoutGroup {
                membership,
                presentation_target: target,
                presentation_target_generation: target_generation,
                allocation_output,
                allocation_output_generation: allocation_generation,
                framebuffer,
                mode_blob_group,
            });
        }

        Ok(Self {
            identity,
            groups: staged,
            memberships,
        })
    }

    pub const fn identity(&self) -> DisplayTransitionIdentity {
        self.identity
    }

    pub fn groups(&self) -> &[DisplayStagedPublishedScanoutGroup] {
        &self.groups
    }

    pub fn memberships(&self) -> &[DisplayScanoutGroupMembershipReplacement] {
        &self.memberships
    }

    pub fn into_parts(
        self,
    ) -> (
        DisplayTransitionIdentity,
        Vec<DisplayStagedPublishedScanoutGroup>,
        Vec<DisplayScanoutGroupMembershipReplacement>,
    ) {
        (self.identity, self.groups, self.memberships)
    }
}

fn validate_group_identity(
    identity: DisplayTransitionIdentity,
    group: &DisplayPreparedKmsScanoutGroup,
) -> Result<(), DisplayPublishedScanoutGroupStagingError> {
    let membership = group.membership();
    if membership.transition() != identity
        || membership.group().device() != identity.device()
        || membership.group().device_generation() != identity.device_generation()
    {
        return Err(DisplayPublishedScanoutGroupStagingError::new(
            DisplayPublishedScanoutGroupStagingFailure::GroupIdentityMismatch,
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPublishedScanoutGroupStagingFailure {
    CapacityReservation,
    GroupIdentityMismatch,
    UnknownOutput(DisplayOutputId),
    OutputMembershipMismatch(DisplayOutputId),
    EmptyMembership,
    PresentationTargetMismatch,
    DuplicatePresentationTarget(KmsPresentationTargetId),
    FramebufferAlreadyTransferred,
    DuplicateFramebuffer(DrmFramebufferId),
    DuplicatePlane(DrmPlaneId),
    FramebufferAlreadyRegistered(DrmFramebufferId),
    ModeBlobAlreadyTransferred,
    ModeBlobDeviceMismatch,
    ModeBlobGenerationMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayPublishedScanoutGroupStagingError {
    failure: DisplayPublishedScanoutGroupStagingFailure,
}

impl DisplayPublishedScanoutGroupStagingError {
    fn new(failure: DisplayPublishedScanoutGroupStagingFailure) -> Self {
        Self { failure }
    }

    pub const fn failure(&self) -> DisplayPublishedScanoutGroupStagingFailure {
        self.failure
    }
}

impl std::fmt::Display for DisplayPublishedScanoutGroupStagingError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "group-aware published-resource staging failed: {:?}",
            self.failure
        )
    }
}

impl std::error::Error for DisplayPublishedScanoutGroupStagingError {}
