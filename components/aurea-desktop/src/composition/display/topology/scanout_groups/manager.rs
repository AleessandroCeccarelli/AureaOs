// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates value-only group transition planning and exact membership binding.

use aurea_display::{
    DisplayPublishedResourcePreflight, DisplayRouteTransitionPlan,
    DisplayScanoutGroupMembershipReplacement,
    DisplayScanoutGroupRegistry, DisplayScanoutGroupTransition,
    DisplayScanoutGroupTransitionError, DisplayTransitionIdentity,
};

use super::{prepare_group_transition, prepare_membership_replacements};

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

    /// Resolves target membership only from exact route/output/generation
    /// bindings supplied by the publication preflight.
    pub(crate) fn prepare_memberships(
        transition: &DisplayScanoutGroupTransition,
        preflight: &DisplayPublishedResourcePreflight,
    ) -> Result<
        Vec<DisplayScanoutGroupMembershipReplacement>,
        DisplayScanoutGroupTransitionError,
    > {
        transition
            .prepare_membership_replacements(preflight)
            .or_else(|_| prepare_membership_replacements(transition, &[]))
    }
}
