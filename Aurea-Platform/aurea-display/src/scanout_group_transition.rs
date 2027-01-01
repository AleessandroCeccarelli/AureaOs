// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Value-only diff between active scanout memberships and a target route plan.

use std::collections::{HashMap, HashSet};

use crate::{
    DisplayRouteTransitionPlan, DisplayScanoutGroupIdentity, DisplayScanoutGroupMembership,
    DisplayScanoutGroupRegistry, DisplayTargetScanoutGroup, DisplayTransitionIdentity,
};

/// One physical group's role in a proposed topology transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisplayScanoutGroupDelta {
    /// A target physical CRTC has no currently published membership.
    Addition { target: DisplayTargetScanoutGroup },
    /// The physical group and all known logical consumers remain identical.
    Retained {
        current: DisplayScanoutGroupMembership,
        target: DisplayTargetScanoutGroup,
    },
    /// Logical membership changes while the physical CRTC and mode remain stable.
    /// Existing framebuffer and mode-blob ownership can be retained.
    MembershipUpdate {
        current: DisplayScanoutGroupMembership,
        target: DisplayTargetScanoutGroup,
    },
    /// The physical group's native mode changes and its scanout resources must be replaced.
    Reconfiguration {
        current: DisplayScanoutGroupMembership,
        target: DisplayTargetScanoutGroup,
    },
    /// The active physical group is absent from the target topology.
    /// This is only a retirement candidate; confirmed detach is still required.
    RetirementCandidate {
        current: DisplayScanoutGroupMembership,
    },
}

impl DisplayScanoutGroupDelta {
    pub const fn requires_confirmed_detach(&self) -> bool {
        matches!(self, Self::RetirementCandidate { .. })
    }
}

/// Complete, deterministic description of target and retiring physical groups.
///
/// This object owns values only. It does not allocate output IDs, transfer KMS
/// resources, mutate the registry, or authorize retirement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayScanoutGroupTransition {
    identity: DisplayTransitionIdentity,
    deltas: Vec<DisplayScanoutGroupDelta>,
}

impl DisplayScanoutGroupTransition {
    pub fn prepare(
        identity: DisplayTransitionIdentity,
        plan: &DisplayRouteTransitionPlan,
        registry: &DisplayScanoutGroupRegistry,
    ) -> Result<Self, DisplayScanoutGroupTransitionError> {
        if plan.device_scope() != Some(identity.device())
            || registry.device() != identity.device()
            || registry.device_generation() != identity.device_generation()
        {
            return Err(DisplayScanoutGroupTransitionError::DeviceScopeMismatch);
        }

        let targets = plan
            .target_scanout_groups()
            .map_err(DisplayScanoutGroupTransitionError::TargetGroups)?;

        let mut current = HashMap::with_capacity(registry.len());
        for membership in registry.iter() {
            for member in membership.members() {
                if plan.unresolved.iter().any(|unresolved| match unresolved {
                    crate::UnresolvedDisplayConnector::MissingIdentity { device, connector }
                    | crate::UnresolvedDisplayConnector::IdentityNeedsReview {
                        device,
                        connector,
                    }
                    | crate::UnresolvedDisplayConnector::IdentityAmbiguous { device, connector }
                    | crate::UnresolvedDisplayConnector::MissingCrtcAssignment {
                        device,
                        connector,
                    } => *device == identity.device() && *connector == member.connector(),
                }) {
                    return Err(
                        DisplayScanoutGroupTransitionError::UnresolvedCurrentMember {
                            group: membership.group(),
                            connector: member.connector(),
                        },
                    );
                }
            }
            current.insert(membership.group(), membership.clone());
        }

        let mut seen = HashSet::with_capacity(targets.len());
        let mut deltas = Vec::with_capacity(targets.len() + current.len());

        for target in targets {
            if target.device != identity.device() {
                return Err(DisplayScanoutGroupTransitionError::TargetDeviceMismatch);
            }
            let group = DisplayScanoutGroupIdentity::new(
                identity.device(),
                identity.device_generation(),
                target.crtc,
            )
            .map_err(|_| DisplayScanoutGroupTransitionError::InvalidDeviceGeneration)?;
            if !seen.insert(group) {
                return Err(DisplayScanoutGroupTransitionError::DuplicateTargetGroup(
                    group,
                ));
            }

            match current.remove(&group) {
                None => deltas.push(DisplayScanoutGroupDelta::Addition { target }),
                Some(previous) => {
                    let delta = if membership_matches_target(&previous, &target) {
                        DisplayScanoutGroupDelta::Retained {
                            current: previous,
                            target,
                        }
                    } else if previous.mode() == target.mode {
                        DisplayScanoutGroupDelta::MembershipUpdate {
                            current: previous,
                            target,
                        }
                    } else {
                        DisplayScanoutGroupDelta::Reconfiguration {
                            current: previous,
                            target,
                        }
                    };
                    deltas.push(delta);
                }
            }
        }

        let mut retiring = current.into_values().collect::<Vec<_>>();
        retiring.sort_by_key(|membership| membership.group().crtc());
        deltas.extend(
            retiring
                .into_iter()
                .map(|current| DisplayScanoutGroupDelta::RetirementCandidate { current }),
        );

        Ok(Self { identity, deltas })
    }

    pub const fn identity(&self) -> DisplayTransitionIdentity {
        self.identity
    }

    pub fn deltas(&self) -> &[DisplayScanoutGroupDelta] {
        &self.deltas
    }

    /// Builds complete replacement candidates from the transition snapshot.
    ///
    /// Unchanged members retain their already-published output identity from the
    /// current membership. Additions and reconfigurations require an exact
    /// route/output/generation binding from preflight. Retirement candidates
    /// are deliberately omitted until confirmed-detach evidence exists.
    pub fn prepare_membership_replacements(
        &self,
        preflight: &crate::DisplayPublishedResourcePreflight,
    ) -> Result<
        Vec<crate::DisplayScanoutGroupMembershipReplacement>,
        DisplayScanoutGroupTransitionError,
    > {
        if preflight.identity() != self.identity {
            return Err(DisplayScanoutGroupTransitionError::PreflightIdentityMismatch);
        }
        let bindings = preflight
            .routes()
            .iter()
            .map(|binding| {
                (
                    binding.route(),
                    binding.output(),
                    binding.output_generation(),
                )
            })
            .collect::<Vec<_>>();
        self.prepare_membership_replacements_from_bindings(&bindings)
    }

    /// Builds complete membership candidates from an exact logical output
    /// binding set, independently of physical framebuffer/mode-blob preflight.
    ///
    /// The caller must provide one binding for every Addition and
    /// Reconfiguration target route. Unchanged members are resolved only from
    /// the current membership snapshot; unrelated or duplicate bindings are
    /// rejected so physical resource preparation cannot fabricate identities.
    pub fn prepare_membership_replacements_from_bindings(
        &self,
        bindings: &[(crate::DisplayTargetRoute, crate::DisplayOutputId, u64)],
    ) -> Result<
        Vec<crate::DisplayScanoutGroupMembershipReplacement>,
        DisplayScanoutGroupTransitionError,
    > {
        let mut seen_bindings = HashSet::with_capacity(bindings.len());
        for (route, _output, generation) in bindings {
            if route.device != self.identity.device() || *generation == 0 {
                return Err(DisplayScanoutGroupTransitionError::InvalidPublishedRouteBinding);
            }
            if !seen_bindings.insert(*route) {
                return Err(
                    DisplayScanoutGroupTransitionError::DuplicatePublishedRouteBinding {
                        connector: route.connector,
                    },
                );
            }
        }

        let mut replacements = Vec::new();
        for delta in &self.deltas {
            let (current, target) = match delta {
                DisplayScanoutGroupDelta::Addition { target } => (None, target),
                DisplayScanoutGroupDelta::Retained { current, target }
                | DisplayScanoutGroupDelta::MembershipUpdate { current, target }
                | DisplayScanoutGroupDelta::Reconfiguration { current, target } => {
                    (Some(current), target)
                }
                DisplayScanoutGroupDelta::RetirementCandidate { .. } => continue,
            };

            let group = DisplayScanoutGroupIdentity::new(
                self.identity.device(),
                self.identity.device_generation(),
                target.crtc,
            )
            .map_err(|_| DisplayScanoutGroupTransitionError::InvalidDeviceGeneration)?;

            let mut members = Vec::with_capacity(target.members.len());
            for target_member in &target.members {
                let (output, generation) = match target_member.change {
                    crate::DisplayScanoutMemberChange::Unchanged { output, generation } => {
                        let existing = current
                            .and_then(|membership| {
                                membership.members().iter().find(|member| {
                                    member.connector() == target_member.route.connector
                                })
                            })
                            .ok_or(DisplayScanoutGroupTransitionError::MissingCurrentMember {
                                connector: target_member.route.connector,
                            })?;
                        if existing.output() != output || existing.output_generation() != generation
                        {
                            return Err(
                                DisplayScanoutGroupTransitionError::CurrentMemberMismatch {
                                    connector: target_member.route.connector,
                                },
                            );
                        }
                        (existing.output(), existing.output_generation())
                    }
                    crate::DisplayScanoutMemberChange::Reconfiguration { output, generation } => {
                        let mut matching = bindings
                            .iter()
                            .filter(|(route, _, _)| *route == target_member.route);
                        let (_, bound_output, bound_generation) = matching.next().ok_or(
                            DisplayScanoutGroupTransitionError::MissingPublishedRouteBinding {
                                connector: target_member.route.connector,
                            },
                        )?;
                        if matching.next().is_some() {
                            return Err(
                                DisplayScanoutGroupTransitionError::DuplicatePublishedRouteBinding {
                                    connector: target_member.route.connector,
                                },
                            );
                        }
                        if *bound_output != output || *bound_generation != generation {
                            return Err(
                                DisplayScanoutGroupTransitionError::CurrentMemberMismatch {
                                    connector: target_member.route.connector,
                                },
                            );
                        }
                        (output, generation)
                    }
                    crate::DisplayScanoutMemberChange::Addition => {
                        let mut matching = bindings
                            .iter()
                            .filter(|(route, _, _)| *route == target_member.route);
                        let (_, output, generation) = matching.next().ok_or(
                            DisplayScanoutGroupTransitionError::MissingPublishedRouteBinding {
                                connector: target_member.route.connector,
                            },
                        )?;
                        if matching.next().is_some() {
                            return Err(
                                DisplayScanoutGroupTransitionError::DuplicatePublishedRouteBinding {
                                    connector: target_member.route.connector,
                                },
                            );
                        }
                        (*output, *generation)
                    }
                };
                members.push(crate::DisplayScanoutGroupMember::new(
                    target_member.route.connector,
                    output,
                    generation,
                ));
            }

            let membership = DisplayScanoutGroupMembership::new(
                group,
                self.identity,
                target.mode,
                target.clone_group,
                members,
            )
            .map_err(DisplayScanoutGroupTransitionError::InvalidMembership)?;

            let expected = current.map(DisplayScanoutGroupMembership::transition);
            replacements.push(crate::DisplayScanoutGroupMembershipReplacement::new(
                expected, membership,
            ));
        }

        let expected_bindings = self
            .deltas
            .iter()
            .flat_map(|delta| match delta {
                DisplayScanoutGroupDelta::Addition { target }
                | DisplayScanoutGroupDelta::MembershipUpdate { target, .. }
                | DisplayScanoutGroupDelta::Reconfiguration { target, .. } => target
                    .members
                    .iter()
                    .filter_map(|member| {
                        matches!(
                            member.change,
                            crate::DisplayScanoutMemberChange::Addition
                                | crate::DisplayScanoutMemberChange::Reconfiguration { .. }
                        )
                        .then_some(member.route)
                    })
                    .collect::<Vec<_>>(),
                _ => Vec::new(),
            })
            .collect::<HashSet<_>>();
        let supplied_bindings = bindings
            .iter()
            .map(|(route, _, _)| *route)
            .collect::<HashSet<_>>();
        if expected_bindings != supplied_bindings {
            return Err(DisplayScanoutGroupTransitionError::InvalidPublishedRouteBinding);
        }

        Ok(replacements)
    }

    pub fn retirement_candidates(&self) -> impl Iterator<Item = &DisplayScanoutGroupMembership> {
        self.deltas.iter().filter_map(|delta| match delta {
            DisplayScanoutGroupDelta::RetirementCandidate { current } => Some(current),
            _ => None,
        })
    }

    pub fn addition_count(&self) -> usize {
        self.deltas
            .iter()
            .filter(|delta| matches!(delta, DisplayScanoutGroupDelta::Addition { .. }))
            .count()
    }

    pub fn reconfiguration_count(&self) -> usize {
        self.deltas
            .iter()
            .filter(|delta| matches!(delta, DisplayScanoutGroupDelta::Reconfiguration { .. }))
            .count()
    }

    pub fn retirement_count(&self) -> usize {
        self.deltas
            .iter()
            .filter(|delta| matches!(delta, DisplayScanoutGroupDelta::RetirementCandidate { .. }))
            .count()
    }
}

fn membership_matches_target(
    current: &DisplayScanoutGroupMembership,
    target: &DisplayTargetScanoutGroup,
) -> bool {
    if current.mode() != target.mode
        || current.clone_group() != target.clone_group
        || current.member_count() != target.members.len()
    {
        return false;
    }

    target.members.iter().all(|target_member| {
        let Some(member) = current
            .members()
            .iter()
            .find(|member| member.connector() == target_member.route.connector)
        else {
            return false;
        };

        match target_member.change {
            crate::DisplayScanoutMemberChange::Unchanged { output, generation }
            | crate::DisplayScanoutMemberChange::Reconfiguration { output, generation } => {
                member.output() == output && member.output_generation() == generation
            }
            crate::DisplayScanoutMemberChange::Addition => false,
        }
    })
}

/// Why a group transition could not be represented safely.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayScanoutGroupTransitionError {
    DeviceScopeMismatch,
    TargetDeviceMismatch,
    InvalidDeviceGeneration,
    DuplicateTargetGroup(DisplayScanoutGroupIdentity),
    UnresolvedCurrentMember {
        group: DisplayScanoutGroupIdentity,
        connector: aurea_drm::DrmConnectorId,
    },
    PreflightIdentityMismatch,
    MissingPublishedRouteBinding {
        connector: aurea_drm::DrmConnectorId,
    },
    DuplicatePublishedRouteBinding {
        connector: aurea_drm::DrmConnectorId,
    },
    InvalidPublishedRouteBinding,
    MissingCurrentMember {
        connector: aurea_drm::DrmConnectorId,
    },
    CurrentMemberMismatch {
        connector: aurea_drm::DrmConnectorId,
    },
    InvalidMembership(crate::DisplayScanoutGroupMembershipError),
    TargetGroups(crate::DisplayTargetScanoutGroupError),
}

impl std::fmt::Display for DisplayScanoutGroupTransitionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "scanout group transition planning failed: {self:?}"
        )
    }
}

impl std::error::Error for DisplayScanoutGroupTransitionError {}
