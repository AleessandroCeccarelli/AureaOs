// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates value-only group transition planning and exact membership binding.

use aurea_display::{
    DisplayOutput, DisplayPhysicalScanoutGroupManager,
    DisplayPhysicalScanoutGroupSetPreparationFailure, DisplayPreparedKmsScanoutGroupSet,
    DisplayPreparedPhysicalScanoutGroup, DisplayRouteTransitionPlan,
    DisplayScanoutGroupMembershipReplacement, DisplayScanoutGroupRegistry,
    DisplayScanoutGroupTransition, DisplayScanoutGroupTransitionError, DisplayTransitionIdentity,
};

use super::{
    prepare_group_transition, prepare_membership_replacements,
    prepare_membership_replacements_from_outputs,
};

/// Coordinates the planning boundary for one device's physical scanout groups.
///
/// This manager does not allocate framebuffers, create mode blobs, mutate the
/// membership registry, publish outputs, or submit KMS. Those operations remain
/// with the per-device Display owner and the serialized publication lifecycle.
pub(crate) struct DisplayScanoutGroupCoordinator;

impl DisplayScanoutGroupCoordinator {
    /// Derives the physical group delta from the admitted route plan and the
    /// exact current membership snapshot owned by the Display runtime.
    pub(crate) fn prepare(
        identity: DisplayTransitionIdentity,
        plan: &DisplayRouteTransitionPlan,
        registry: &DisplayScanoutGroupRegistry,
    ) -> Result<DisplayScanoutGroupTransition, DisplayScanoutGroupTransitionError> {
        prepare_group_transition(identity, plan, registry)
    }

    /// Resolves changed members against the authoritative published output
    /// snapshot, while unchanged members remain tied to current membership.
    pub(crate) fn prepare_published_memberships(
        transition: &DisplayScanoutGroupTransition,
        outputs: &[DisplayOutput],
    ) -> Result<Vec<DisplayScanoutGroupMembershipReplacement>, DisplayScanoutGroupTransitionError>
    {
        prepare_membership_replacements_from_outputs(transition, outputs)
    }

    /// Binds every newly allocated physical group after publication and
    /// validates the complete transition-wide resource set. Retained and
    /// membership-only groups are represented by replacements without new
    /// physical allocations.
    pub(crate) fn prepare_published_resource_set(
        transition: &DisplayScanoutGroupTransition,
        physical_groups: Vec<DisplayPreparedPhysicalScanoutGroup>,
        memberships: Vec<DisplayScanoutGroupMembershipReplacement>,
    ) -> Result<DisplayPreparedKmsScanoutGroupSet, DisplayPhysicalScanoutGroupSetPreparationFailure>
    {
        DisplayPhysicalScanoutGroupManager::prepare_published_group_set(
            transition,
            physical_groups,
            memberships,
        )
    }

    /// Resolves target membership only from exact route/output/generation
    /// bindings returned by the exact output-registration transaction.
    pub(crate) fn prepare_memberships(
        transition: &DisplayScanoutGroupTransition,
        bindings: &[(
            aurea_display::DisplayTargetRoute,
            aurea_display::DisplayOutputId,
            u64,
        )],
    ) -> Result<Vec<DisplayScanoutGroupMembershipReplacement>, DisplayScanoutGroupTransitionError>
    {
        prepare_membership_replacements(transition, bindings)
    }
}
