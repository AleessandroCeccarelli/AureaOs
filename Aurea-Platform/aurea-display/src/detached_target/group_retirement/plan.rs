// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable preflight plan for complete physical-target retirement.

use std::collections::{HashMap, HashSet};

use aurea_drm::DrmCrtcId;
use aurea_kms::KmsPresentationTargetId;

use crate::{
    DisplayOutput, DisplayOutputId, DisplayOutputRegistry, DisplayScanoutGroupIdentity,
    DisplayScanoutGroupMembership, DisplayScanoutGroupRegistry,
};

/// One complete physical target and all of its logical output generations.
#[derive(Debug, Clone)]
pub(super) struct DisplayDetachedTargetRetirementGroup {
    target: KmsPresentationTargetId,
    target_generation: u64,
    crtc: DrmCrtcId,
    outputs: Vec<DisplayOutput>,
    membership: DisplayScanoutGroupMembership,
}

impl DisplayDetachedTargetRetirementGroup {
    pub(super) const fn target(&self) -> KmsPresentationTargetId {
        self.target
    }
    pub(super) const fn target_generation(&self) -> u64 {
        self.target_generation
    }
    pub(super) const fn crtc(&self) -> DrmCrtcId {
        self.crtc
    }
    pub(super) fn outputs(&self) -> &[DisplayOutput] {
        &self.outputs
    }
    pub(super) fn membership(&self) -> &DisplayScanoutGroupMembership {
        &self.membership
    }
}

/// Validated, immutable selection of complete physical targets for teardown.
///
/// Preparation is read-only. It does not submit DRM requests, mutate output
/// generations, move framebuffer guards or retire mode blobs.
#[derive(Debug)]
pub(super) struct DisplayDetachedTargetRetirementPlan {
    groups: Vec<DisplayDetachedTargetRetirementGroup>,
}

impl DisplayDetachedTargetRetirementPlan {
    pub(super) fn prepare(
        device: aurea_drm::DrmDeviceIdentity,
        device_generation: u64,
        registry: &DisplayOutputRegistry,
        memberships: &DisplayScanoutGroupRegistry,
        selected: &[(DisplayOutputId, u64)],
    ) -> Result<Self, DisplayDetachedTargetRetirementPlanError> {
        if device_generation == 0
            || memberships.device() != device
            || memberships.device_generation() != device_generation
        {
            return Err(DisplayDetachedTargetRetirementPlanError::DeviceScopeMismatch);
        }
        if selected.is_empty() {
            return Err(DisplayDetachedTargetRetirementPlanError::EmptySelection);
        }

        let mut selected_ids = HashSet::with_capacity(selected.len());
        let mut by_target = HashMap::<KmsPresentationTargetId, Vec<DisplayOutput>>::new();
        for (id, generation) in selected.iter().copied() {
            if !selected_ids.insert(id) {
                return Err(DisplayDetachedTargetRetirementPlanError::DuplicateOutput(
                    id,
                ));
            }
            let output = registry
                .get(id)
                .ok_or(DisplayDetachedTargetRetirementPlanError::UnknownOutput(id))?;
            if output.device() != device {
                return Err(DisplayDetachedTargetRetirementPlanError::DeviceScopeMismatch);
            }
            if output.generation() != generation {
                return Err(
                    DisplayDetachedTargetRetirementPlanError::OutputGenerationMismatch {
                        output: id,
                        expected: output.generation(),
                        actual: generation,
                    },
                );
            }
            by_target
                .entry(output.presentation_target())
                .or_default()
                .push(output.clone());
        }

        let mut groups = Vec::with_capacity(by_target.len());
        for (target, mut outputs) in by_target {
            outputs.sort_by_key(|output| output.id());
            let first = outputs
                .first()
                .ok_or(DisplayDetachedTargetRetirementPlanError::EmptyTarget)?;
            let target_generation = first.presentation_target_generation();
            let crtc = first.crtc();

            if outputs.iter().any(|output| {
                output.presentation_target_generation() != target_generation
                    || output.crtc() != crtc
            }) {
                return Err(DisplayDetachedTargetRetirementPlanError::TargetBindingMismatch);
            }

            let current_target_members = registry
                .presentation_target_members(target)
                .map(|output| (output.id(), output.generation()))
                .collect::<HashSet<_>>();
            let selected_target_members = outputs
                .iter()
                .map(|output| (output.id(), output.generation()))
                .collect::<HashSet<_>>();
            if current_target_members != selected_target_members {
                return Err(DisplayDetachedTargetRetirementPlanError::IncompleteTarget {
                    target,
                    expected: current_target_members.len(),
                    selected: selected_target_members.len(),
                });
            }

            let group_identity = DisplayScanoutGroupIdentity::new(device, device_generation, crtc)
                .map_err(|_| DisplayDetachedTargetRetirementPlanError::DeviceScopeMismatch)?;
            let membership = memberships
                .get(group_identity)
                .cloned()
                .ok_or(DisplayDetachedTargetRetirementPlanError::MembershipMissing)?;
            if membership.member_count() != outputs.len()
                || outputs.iter().any(|output| {
                    !membership.members().iter().any(|member| {
                        member.output() == output.id()
                            && member.output_generation() == output.generation()
                            && member.connector() == output.connector()
                    })
                })
            {
                return Err(DisplayDetachedTargetRetirementPlanError::MembershipMismatch);
            }

            groups.push(DisplayDetachedTargetRetirementGroup {
                target,
                target_generation,
                crtc,
                outputs,
                membership,
            });
        }
        groups.sort_by_key(|group| group.target().raw());
        Ok(Self { groups })
    }

    pub(super) fn groups(&self) -> &[DisplayDetachedTargetRetirementGroup] {
        &self.groups
    }

    pub(super) fn output_generations(&self) -> Vec<(DisplayOutputId, u64)> {
        self.groups
            .iter()
            .flat_map(|group| {
                group
                    .outputs()
                    .iter()
                    .map(|output| (output.id(), output.generation()))
            })
            .collect()
    }

    /// Correlates KMS's post-disable physical target records against this
    /// complete immutable plan. No Display state is mutated here.
    pub(super) fn validate_kms_detached_targets(
        &self,
        detached: &[aurea_kms::KmsDetachedPresentationTarget],
    ) -> Result<(), DisplayDetachedTargetRetirementKmsError> {
        if detached.len() != self.groups.len() {
            return Err(
                DisplayDetachedTargetRetirementKmsError::TargetCountMismatch {
                    expected: self.groups.len(),
                    actual: detached.len(),
                },
            );
        }

        // The plan and KMS target set are both small, bounded teardown batches.
        // Pairwise checks avoid allocating HashSets or cloning framebuffer IDs
        // after the irreversible kernel disable has already completed.
        for (index, target) in detached.iter().enumerate() {
            if detached[..index]
                .iter()
                .any(|previous| previous.presentation_target() == target.presentation_target())
            {
                return Err(DisplayDetachedTargetRetirementKmsError::DuplicateTarget);
            }
            if !self.groups.iter().any(|group| {
                group.target() == target.presentation_target()
                    && group.target_generation() == target.generation()
            }) {
                return Err(DisplayDetachedTargetRetirementKmsError::UnexpectedTarget);
            }
        }

        for group in &self.groups {
            let target = detached
                .iter()
                .find(|target| {
                    target.presentation_target() == group.target()
                        && target.generation() == group.target_generation()
                })
                .ok_or(DisplayDetachedTargetRetirementKmsError::MissingTarget)?;
            if target.crtc_id() != group.crtc().raw() {
                return Err(DisplayDetachedTargetRetirementKmsError::CrtcMismatch {
                    expected: group.crtc().raw(),
                    actual: target.crtc_id(),
                });
            }
        }

        for (target_index, target) in detached.iter().enumerate() {
            for (framebuffer_index, framebuffer) in target.framebuffers().iter().enumerate() {
                if detached[target_index + 1..]
                    .iter()
                    .flat_map(|other| other.framebuffers())
                    .chain(target.framebuffers()[framebuffer_index + 1..].iter())
                    .any(|other| other == framebuffer)
                {
                    return Err(
                        DisplayDetachedTargetRetirementKmsError::DuplicateFramebuffer(*framebuffer),
                    );
                }
            }
        }
        Ok(())
    }

    /// Reserves exact membership snapshots for the group-level retirement
    /// commit. Preparation remains read-only with respect to the registry.
    pub(super) fn prepare_membership_retirement(
        &self,
        registry: &DisplayScanoutGroupRegistry,
    ) -> Result<
        crate::scanout_group_registry::DisplayScanoutGroupRegistryPreparedRetirement,
        DisplayScanoutGroupRetirementPreparationError,
    > {
        if self.groups.iter().any(|group| {
            group.membership().group().device() != registry.device()
                || group.membership().group().device_generation() != registry.device_generation()
        }) {
            return Err(DisplayScanoutGroupRetirementPreparationError::DeviceScopeMismatch);
        }
        registry
            .prepare_retirements_batch(
                self.groups
                    .iter()
                    .map(|group| group.membership().clone())
                    .collect(),
            )
            .map_err(DisplayScanoutGroupRetirementPreparationError::Registry)
    }

    /// Revalidates the prepared membership token immediately before the
    /// caller commits the output-generation retirement batch.
    pub(super) fn validate_membership_retirement(
        registry: &DisplayScanoutGroupRegistry,
        prepared: &crate::scanout_group_registry::DisplayScanoutGroupRegistryPreparedRetirement,
    ) -> Result<(), DisplayScanoutGroupRetirementPreparationError> {
        registry
            .validate_prepared_retirements_batch(prepared)
            .map_err(DisplayScanoutGroupRetirementPreparationError::Registry)
    }

    /// Commits the exact prevalidated membership removals. The caller must
    /// invoke this only after output and physical-resource retirement succeeds.
    pub(super) fn commit_membership_retirement(
        registry: &mut DisplayScanoutGroupRegistry,
        prepared: crate::scanout_group_registry::DisplayScanoutGroupRegistryPreparedRetirement,
    ) -> Vec<DisplayScanoutGroupMembership> {
        registry.commit_prepared_retirements_batch(prepared)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DisplayDetachedTargetRetirementKmsError {
    TargetCountMismatch { expected: usize, actual: usize },
    MissingTarget,
    DuplicateTarget,
    UnexpectedTarget,
    CrtcMismatch { expected: u32, actual: u32 },
    DuplicateFramebuffer(aurea_drm::DrmFramebufferId),
}

#[derive(Debug)]
pub(super) enum DisplayScanoutGroupRetirementPreparationError {
    DeviceScopeMismatch,
    Registry(crate::DisplayScanoutGroupRegistryError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DisplayDetachedTargetRetirementPlanError {
    DeviceScopeMismatch,
    EmptySelection,
    EmptyTarget,
    DuplicateOutput(DisplayOutputId),
    UnknownOutput(DisplayOutputId),
    OutputGenerationMismatch {
        output: DisplayOutputId,
        expected: u64,
        actual: u64,
    },
    TargetBindingMismatch,
    IncompleteTarget {
        target: KmsPresentationTargetId,
        expected: usize,
        selected: usize,
    },
    MembershipMissing,
    MembershipMismatch,
}
