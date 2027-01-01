// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Complete set of newly prepared physical scanout owners for one transition.

use crate::{
    DisplayPreparedKmsScanoutGroup, DisplayScanoutGroupDelta,
    DisplayScanoutGroupMembershipReplacement, DisplayScanoutGroupTransition,
    DisplayTransitionIdentity,
};

/// Owns exactly the physical groups that require new GBM/KMS resources.
///
/// Retained groups and membership-only updates deliberately have no entry:
/// their current physical owner remains authoritative across the transition.
pub struct DisplayPreparedKmsScanoutGroupSet {
    identity: DisplayTransitionIdentity,
    groups: Vec<DisplayPreparedKmsScanoutGroup>,
    memberships: Vec<DisplayScanoutGroupMembershipReplacement>,
}

impl DisplayPreparedKmsScanoutGroupSet {
    pub fn new(
        transition: &DisplayScanoutGroupTransition,
        mut groups: Vec<DisplayPreparedKmsScanoutGroup>,
        memberships: Vec<DisplayScanoutGroupMembershipReplacement>,
    ) -> Result<
        Self,
        (
            DisplayPreparedKmsScanoutGroupSetError,
            Vec<DisplayPreparedKmsScanoutGroup>,
            Vec<DisplayScanoutGroupMembershipReplacement>,
        ),
    > {
        let expected = transition
            .deltas()
            .iter()
            .filter_map(|delta| match delta {
                DisplayScanoutGroupDelta::Addition { target }
                | DisplayScanoutGroupDelta::Reconfiguration { target, .. } => Some(target),
                DisplayScanoutGroupDelta::Retained { .. }
                | DisplayScanoutGroupDelta::MembershipUpdate { .. }
                | DisplayScanoutGroupDelta::RetirementCandidate { .. } => None,
            })
            .collect::<Vec<_>>();

        let mut membership_groups = std::collections::HashSet::with_capacity(memberships.len());
        let expected_memberships = transition
            .deltas()
            .iter()
            .filter_map(|delta| match delta {
                DisplayScanoutGroupDelta::Addition { target }
                | DisplayScanoutGroupDelta::Retained { target, .. }
                | DisplayScanoutGroupDelta::MembershipUpdate { target, .. }
                | DisplayScanoutGroupDelta::Reconfiguration { target, .. } => Some(target.crtc),
                DisplayScanoutGroupDelta::RetirementCandidate { .. } => None,
            })
            .collect::<std::collections::HashSet<_>>();
        for replacement in &memberships {
            let group = replacement.next().group();
            if group.device() != transition.identity().device()
                || group.device_generation() != transition.identity().device_generation()
                || !membership_groups.insert(group.crtc())
            {
                return Err((
                    DisplayPreparedKmsScanoutGroupSetError::MembershipSetMismatch,
                    groups,
                    memberships,
                ));
            }
        }
        if membership_groups != expected_memberships {
            return Err((
                DisplayPreparedKmsScanoutGroupSetError::MembershipSetMismatch,
                groups,
                memberships,
            ));
        }

        // Validate every logical membership replacement against its target,
        // including retained and membership-only groups that intentionally
        // have no newly allocated physical owner in this prepared set.
        for replacement in &memberships {
            let membership = replacement.next();
            let Some(target) = transition.deltas().iter().find_map(|delta| match delta {
                DisplayScanoutGroupDelta::Addition { target }
                | DisplayScanoutGroupDelta::Retained { target, .. }
                | DisplayScanoutGroupDelta::MembershipUpdate { target, .. }
                | DisplayScanoutGroupDelta::Reconfiguration { target, .. }
                    if target.device == membership.group().device()
                        && target.crtc == membership.crtc() =>
                {
                    Some(target)
                }
                DisplayScanoutGroupDelta::Addition { .. }
                | DisplayScanoutGroupDelta::Retained { .. }
                | DisplayScanoutGroupDelta::MembershipUpdate { .. }
                | DisplayScanoutGroupDelta::Reconfiguration { .. }
                | DisplayScanoutGroupDelta::RetirementCandidate { .. } => None,
            }) else {
                return Err((
                    DisplayPreparedKmsScanoutGroupSetError::MembershipMismatch,
                    groups,
                    memberships,
                ));
            };
            if membership.transition() != transition.identity()
                || membership.mode() != target.mode
                || membership.clone_group() != target.clone_group
                || membership.member_count() != target.members.len()
                || target.members.iter().any(|target_member| {
                    let Some(member) = membership
                        .members()
                        .iter()
                        .find(|member| member.connector() == target_member.route.connector)
                    else {
                        return true;
                    };
                    match target_member.change {
                        crate::DisplayScanoutMemberChange::Unchanged { output, generation }
                        | crate::DisplayScanoutMemberChange::Reconfiguration {
                            output,
                            generation,
                        } => member.output() != output || member.output_generation() != generation,
                        crate::DisplayScanoutMemberChange::Addition => false,
                    }
                })
            {
                return Err((
                    DisplayPreparedKmsScanoutGroupSetError::MembershipMismatch,
                    groups,
                    memberships,
                ));
            }
        }

        groups.sort_by_key(|group| group.membership().crtc());
        if groups.len() != expected.len() {
            return Err((
                DisplayPreparedKmsScanoutGroupSetError::GroupCountMismatch,
                groups,
                memberships,
            ));
        }

        for pair in groups.windows(2) {
            if pair[0].membership().group() == pair[1].membership().group() {
                return Err((
                    DisplayPreparedKmsScanoutGroupSetError::DuplicateGroup,
                    groups,
                    memberships,
                ));
            }
        }

        for target in expected {
            let Some(prepared) = groups.iter().find(|group| {
                group.membership().group().device() == target.device
                    && group.membership().group().device_generation()
                        == transition.identity().device_generation()
                    && group.membership().crtc() == target.crtc
            }) else {
                return Err((
                    DisplayPreparedKmsScanoutGroupSetError::MissingGroup,
                    groups,
                    memberships,
                ));
            };
            let membership = prepared.membership();
            let Some(expected_membership) = memberships
                .iter()
                .find(|replacement| replacement.next().group() == membership.group())
            else {
                return Err((
                    DisplayPreparedKmsScanoutGroupSetError::MembershipMismatch,
                    groups,
                    memberships,
                ));
            };
            if membership != expected_membership.next()
                || membership.transition() != transition.identity()
                || membership.group().device() != target.device
                || membership.group().device_generation()
                    != transition.identity().device_generation()
                || membership.crtc() != target.crtc
                || membership.mode() != target.mode
                || membership.clone_group() != target.clone_group
                || membership.member_count() != target.members.len()
                || target.members.iter().any(|target_member| {
                    !membership
                        .members()
                        .iter()
                        .any(|member| member.connector() == target_member.route.connector)
                })
            {
                return Err((
                    DisplayPreparedKmsScanoutGroupSetError::MembershipMismatch,
                    groups,
                    memberships,
                ));
            }
        }

        Ok(Self {
            identity: transition.identity(),
            groups,
            memberships,
        })
    }

    pub const fn identity(&self) -> DisplayTransitionIdentity {
        self.identity
    }

    pub fn groups(&self) -> &[DisplayPreparedKmsScanoutGroup] {
        &self.groups
    }

    pub fn groups_mut(&mut self) -> &mut [DisplayPreparedKmsScanoutGroup] {
        &mut self.groups
    }

    /// Returns the complete logical membership replacement set, including
    /// retained and membership-only groups that have no new physical owner.
    pub fn memberships(&self) -> &[DisplayScanoutGroupMembershipReplacement] {
        &self.memberships
    }

    /// Transfers physical owners and their exact logical membership batch
    /// together so later slot/publication stages cannot separate their scope.
    pub fn into_parts(
        self,
    ) -> (
        Vec<DisplayPreparedKmsScanoutGroup>,
        Vec<DisplayScanoutGroupMembershipReplacement>,
    ) {
        (self.groups, self.memberships)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPreparedKmsScanoutGroupSetError {
    GroupCountMismatch,
    DuplicateGroup,
    MissingGroup,
    MembershipMismatch,
    MembershipSetMismatch,
}

impl std::fmt::Display for DisplayPreparedKmsScanoutGroupSetError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::GroupCountMismatch => formatter
                .write_str("prepared physical scanout group count does not match the transition"),
            Self::DuplicateGroup => {
                formatter.write_str("prepared physical scanout group set repeats a CRTC")
            }
            Self::MissingGroup => formatter.write_str("prepared physical scanout group is missing"),
            Self::MembershipMismatch => formatter
                .write_str("prepared physical scanout group does not match the target membership"),
            Self::MembershipSetMismatch => formatter.write_str(
                "scanout membership replacements do not exactly cover the transition target groups",
            ),
        }
    }
}

impl std::error::Error for DisplayPreparedKmsScanoutGroupSetError {}
