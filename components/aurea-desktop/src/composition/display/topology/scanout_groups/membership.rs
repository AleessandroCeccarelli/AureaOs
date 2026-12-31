// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Exact logical output membership binding for physical scanout groups.

use aurea_display::{
    DisplayOutput, DisplayOutputId, DisplayScanoutGroupDelta,
    DisplayScanoutGroupMembershipReplacement, DisplayScanoutGroupTransition,
    DisplayScanoutGroupTransitionError, DisplayTargetRoute,
};

/// Produces complete membership replacements from exact publication bindings.
///
/// The underlying transition validates that every changed target route has one
/// matching output ID and generation, and that unchanged members still match
/// the current membership snapshot. No output identity is synthesized here.
pub(crate) fn prepare_membership_replacements(
    transition: &DisplayScanoutGroupTransition,
    bindings: &[(DisplayTargetRoute, DisplayOutputId, u64)],
) -> Result<
    Vec<DisplayScanoutGroupMembershipReplacement>,
    DisplayScanoutGroupTransitionError,
> {
    transition.prepare_membership_replacements_from_bindings(bindings)
}

/// Resolves every newly added or reconfigured route against the authoritative
/// published output snapshot. Retained members are intentionally taken from
/// the transition's current membership snapshot, not rebound from this list.
pub(crate) fn prepare_membership_replacements_from_outputs(
    transition: &DisplayScanoutGroupTransition,
    outputs: &[DisplayOutput],
) -> Result<
    Vec<DisplayScanoutGroupMembershipReplacement>,
    DisplayScanoutGroupTransitionError,
> {
    let mut bindings = Vec::new();
    for delta in transition.deltas() {
        let target = match delta {
            DisplayScanoutGroupDelta::Addition { target }
            | DisplayScanoutGroupDelta::Reconfiguration { target, .. } => target,
            DisplayScanoutGroupDelta::Retained { .. }
            | DisplayScanoutGroupDelta::MembershipUpdate { .. }
            | DisplayScanoutGroupDelta::RetirementCandidate { .. } => continue,
        };
        for member in &target.members {
            if !matches!(
                member.change,
                aurea_display::DisplayScanoutMemberChange::Addition
                    | aurea_display::DisplayScanoutMemberChange::Reconfiguration { .. }
            ) {
                continue;
            }
            let mut matching = outputs.iter().filter(|output| {
                let Some(route) = output.route() else {
                    return false;
                };
                output.device() == member.route.device
                    && output.connector() == member.route.connector
                    && output.crtc() == member.route.crtc
                    && route.encoder_id == member.route.encoder_id
                    && route.mode == member.route.mode
                    && route.clone_group == member.route.clone_group
            });
            let output = matching.next().ok_or(
                DisplayScanoutGroupTransitionError::MissingPublishedRouteBinding {
                    connector: member.route.connector,
                },
            )?;
            if matching.next().is_some() {
                return Err(
                    DisplayScanoutGroupTransitionError::DuplicatePublishedRouteBinding {
                        connector: member.route.connector,
                    },
                );
            }
            bindings.push((member.route, output.id(), output.generation()));
        }
    }
    prepare_membership_replacements(transition, &bindings)
}
