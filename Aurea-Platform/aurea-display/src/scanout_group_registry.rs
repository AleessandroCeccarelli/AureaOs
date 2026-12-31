// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-device registry of validated logical scanout-group memberships.

use std::collections::HashMap;

use aurea_drm::DrmDeviceIdentity;

use crate::{
    DisplayScanoutGroupIdentity, DisplayScanoutGroupMembership, DisplayTransitionIdentity,
};

/// Display-owned authority for the current logical membership of each physical CRTC.
///
/// The registry is mutated only by the serialized Display transition and
/// retirement paths. Other subsystems may inspect snapshots, but cannot publish
/// membership independently of Display's coordinated resource ownership.
/// Concrete framebuffer guards and CRTC mode blobs remain in their dedicated
/// resource owners; this registry is the sole authority for which logical
/// outputs consume each physical scanout group.
#[derive(Debug)]
pub struct DisplayScanoutGroupRegistry {
    device: DrmDeviceIdentity,
    device_generation: u64,
    memberships: HashMap<DisplayScanoutGroupIdentity, DisplayScanoutGroupMembership>,
}

impl DisplayScanoutGroupRegistry {
    pub fn new(
        device: DrmDeviceIdentity,
        device_generation: u64,
    ) -> Result<Self, DisplayScanoutGroupRegistryError> {
        if device_generation == 0 {
            return Err(DisplayScanoutGroupRegistryError::InvalidDeviceGeneration);
        }
        Ok(Self {
            device,
            device_generation,
            memberships: HashMap::new(),
        })
    }

    pub const fn device(&self) -> DrmDeviceIdentity {
        self.device
    }
    pub const fn device_generation(&self) -> u64 {
        self.device_generation
    }

    pub fn get(
        &self,
        identity: DisplayScanoutGroupIdentity,
    ) -> Option<&DisplayScanoutGroupMembership> {
        self.memberships.get(&identity)
    }

    pub fn iter(&self) -> impl Iterator<Item = &DisplayScanoutGroupMembership> {
        self.memberships.values()
    }

    pub fn len(&self) -> usize {
        self.memberships.len()
    }
    pub fn is_empty(&self) -> bool {
        self.memberships.is_empty()
    }

    /// Validates retirement of one exact, single-consumer physical group.
    ///
    /// Multi-member groups are deliberately rejected: a physical CRTC must be
    /// detached and all of its logical consumers retired as one future
    /// group-level operation. The current connector-local detach path cannot
    /// provide that proof.
    pub(crate) fn validate_retirement(
        &self,
        expected: &DisplayScanoutGroupMembership,
    ) -> Result<(), DisplayScanoutGroupRegistryError> {
        let group = expected.group();
        if group.device() != self.device || group.device_generation() != self.device_generation {
            return Err(DisplayScanoutGroupRegistryError::DeviceScopeMismatch);
        }
        if expected.member_count() != 1 {
            return Err(
                DisplayScanoutGroupRegistryError::MembershipHasMultipleMembers {
                    members: expected.member_count(),
                },
            );
        }
        match self.memberships.get(&group) {
            Some(current) if current == expected => Ok(()),
            Some(_) => Err(DisplayScanoutGroupRegistryError::MembershipMismatch),
            None => Err(DisplayScanoutGroupRegistryError::ExpectedMembershipMissing),
        }
    }

    /// Removes one exact membership after Display has completed physical
    /// detach, framebuffer destruction, mode-blob retirement and output
    /// generation retirement. The expected snapshot prevents stale removal.
    pub(crate) fn retire_membership(
        &mut self,
        expected: &DisplayScanoutGroupMembership,
    ) -> Result<DisplayScanoutGroupMembership, DisplayScanoutGroupRegistryError> {
        self.validate_retirement(expected)?;
        self.memberships
            .remove(&expected.group())
            .ok_or(DisplayScanoutGroupRegistryError::ExpectedMembershipMissing)
    }

    /// Prepares retirement of a complete set of physical scanout memberships.
    /// Multi-member groups are accepted here because the caller must supply
    /// the exact complete membership snapshot after group-level detach.
    pub(crate) fn prepare_retirements_batch(
        &self,
        expected: Vec<DisplayScanoutGroupMembership>,
    ) -> Result<DisplayScanoutGroupRegistryPreparedRetirement, DisplayScanoutGroupRegistryError>
    {
        let mut seen = std::collections::HashSet::with_capacity(expected.len());
        for membership in &expected {
            let group = membership.group();
            if group.device() != self.device || group.device_generation() != self.device_generation
            {
                return Err(DisplayScanoutGroupRegistryError::DeviceScopeMismatch);
            }
            if !seen.insert(group) {
                return Err(DisplayScanoutGroupRegistryError::DuplicateGroup(group));
            }
            match self.memberships.get(&group) {
                Some(current) if current == membership => {}
                Some(_) => return Err(DisplayScanoutGroupRegistryError::MembershipMismatch),
                None => return Err(DisplayScanoutGroupRegistryError::ExpectedMembershipMissing),
            }
        }
        let mut retired = Vec::new();
        retired
            .try_reserve(expected.len())
            .map_err(|_| DisplayScanoutGroupRegistryError::CapacityReservationFailed)?;
        Ok(DisplayScanoutGroupRegistryPreparedRetirement {
            device: self.device,
            device_generation: self.device_generation,
            expected,
            retired,
        })
    }

    /// Revalidates a prepared group retirement without changing membership.
    pub(crate) fn validate_prepared_retirements_batch(
        &self,
        prepared: &DisplayScanoutGroupRegistryPreparedRetirement,
    ) -> Result<(), DisplayScanoutGroupRegistryError> {
        if self.device != prepared.device || self.device_generation != prepared.device_generation {
            return Err(DisplayScanoutGroupRegistryError::DeviceScopeMismatch);
        }
        for membership in &prepared.expected {
            match self.memberships.get(&membership.group()) {
                Some(current) if current == membership => {}
                Some(_) => return Err(DisplayScanoutGroupRegistryError::MembershipMismatch),
                None => return Err(DisplayScanoutGroupRegistryError::ExpectedMembershipMissing),
            }
        }
        Ok(())
    }

    /// Commits an exact prevalidated retirement batch. The caller must
    /// revalidate immediately before mutating other owners; no allocation or
    /// fallible validation remains in this commit operation.
    pub(crate) fn commit_prepared_retirements_batch(
        &mut self,
        prepared: DisplayScanoutGroupRegistryPreparedRetirement,
    ) -> Vec<DisplayScanoutGroupMembership> {
        debug_assert_eq!(self.device, prepared.device);
        debug_assert_eq!(self.device_generation, prepared.device_generation);
        let mut prepared = prepared;
        for membership in prepared.expected {
            if let Some(retired) = self.memberships.remove(&membership.group()) {
                prepared.retired.push(retired);
            }
        }
        prepared.retired
    }

    /// Replaces one complete membership snapshot using compare-and-replace.
    ///
    /// expected_transition must be None for a new group, or the exact
    /// transition currently recorded for an existing group. The incoming
    /// transition sequence must advance monotonically. All validation and
    /// capacity reservation happen before the current snapshot is replaced.
    pub(crate) fn replace_membership(
        &mut self,
        expected_transition: Option<DisplayTransitionIdentity>,
        next: DisplayScanoutGroupMembership,
    ) -> Result<Option<DisplayScanoutGroupMembership>, DisplayScanoutGroupRegistryError> {
        let group = next.group();
        if group.device() != self.device || group.device_generation() != self.device_generation {
            return Err(DisplayScanoutGroupRegistryError::DeviceScopeMismatch);
        }
        let transition = next.transition();
        if transition.device() != self.device
            || transition.device_generation() != self.device_generation
        {
            return Err(DisplayScanoutGroupRegistryError::DeviceScopeMismatch);
        }

        let current = self.memberships.get(&group);
        match (current, expected_transition) {
            (None, None) => {}
            (Some(current), Some(expected)) if current.transition() == expected => {
                if transition.sequence() <= expected.sequence() {
                    return Err(DisplayScanoutGroupRegistryError::NonAdvancingTransition {
                        current: expected.sequence(),
                        next: transition.sequence(),
                    });
                }
            }
            (None, Some(_)) => {
                return Err(DisplayScanoutGroupRegistryError::ExpectedMembershipMissing);
            }
            (Some(_), None) => {
                return Err(DisplayScanoutGroupRegistryError::UnexpectedExistingMembership);
            }
            (Some(current), Some(expected)) => {
                return Err(DisplayScanoutGroupRegistryError::StaleExpectedTransition {
                    expected: expected.sequence(),
                    actual: current.transition().sequence(),
                });
            }
        }

        if current.is_none() {
            self.memberships
                .try_reserve(1)
                .map_err(|_| DisplayScanoutGroupRegistryError::CapacityReservationFailed)?;
        }

        Ok(self.memberships.insert(group, next))
    }
    /// Validates a complete membership batch and reserves every allocation
    /// needed by its eventual commit. The returned token is crate-private and
    /// can only be consumed by the serialized Display publication path.
    pub(crate) fn prepare_memberships_batch(
        &mut self,
        replacements: Vec<DisplayScanoutGroupMembershipReplacement>,
    ) -> Result<DisplayScanoutGroupRegistryPreparedBatch, DisplayScanoutGroupRegistryBatchError>
    {
        let mut seen = std::collections::HashSet::with_capacity(replacements.len());
        let mut additions = 0usize;
        let mut validation_failure = None;

        for replacement in &replacements {
            let next = &replacement.next;
            let group = next.group();
            if !seen.insert(group) {
                validation_failure = Some(DisplayScanoutGroupRegistryError::DuplicateGroup(group));
                break;
            }
            if group.device() != self.device
                || group.device_generation() != self.device_generation
                || next.transition().device() != self.device
                || next.transition().device_generation() != self.device_generation
            {
                validation_failure = Some(DisplayScanoutGroupRegistryError::DeviceScopeMismatch);
                break;
            }
            let current = self.memberships.get(&group);
            match (current, replacement.expected_transition) {
                (None, None) => additions += 1,
                (Some(current), Some(expected)) if current.transition() == expected => {
                    if next.transition().sequence() <= expected.sequence() {
                        validation_failure =
                            Some(DisplayScanoutGroupRegistryError::NonAdvancingTransition {
                                current: expected.sequence(),
                                next: next.transition().sequence(),
                            });
                        break;
                    }
                }
                (None, Some(_)) => {
                    validation_failure =
                        Some(DisplayScanoutGroupRegistryError::ExpectedMembershipMissing);
                    break;
                }
                (Some(_), None) => {
                    validation_failure =
                        Some(DisplayScanoutGroupRegistryError::UnexpectedExistingMembership);
                    break;
                }
                (Some(current), Some(expected)) => {
                    validation_failure =
                        Some(DisplayScanoutGroupRegistryError::StaleExpectedTransition {
                            expected: expected.sequence(),
                            actual: current.transition().sequence(),
                        });
                    break;
                }
            }
        }
        if let Some(failure) = validation_failure {
            return Err(DisplayScanoutGroupRegistryBatchError {
                failure,
                replacements,
            });
        }

        if self.memberships.try_reserve(additions).is_err() {
            return Err(DisplayScanoutGroupRegistryBatchError {
                failure: DisplayScanoutGroupRegistryError::CapacityReservationFailed,
                replacements,
            });
        }

        let mut previous = Vec::new();
        if previous.try_reserve(replacements.len()).is_err() {
            return Err(DisplayScanoutGroupRegistryBatchError {
                failure: DisplayScanoutGroupRegistryError::CapacityReservationFailed,
                replacements,
            });
        }

        Ok(DisplayScanoutGroupRegistryPreparedBatch {
            device: self.device,
            device_generation: self.device_generation,
            replacements,
            previous,
        })
    }

    /// Rechecks the prepared batch against the current registry without
    /// allocating. The publication coordinator calls this before mutating any
    /// concrete resource owner, protecting against a token made stale by an
    /// intervening standalone registry update.
    pub(crate) fn validate_prepared_memberships_batch(
        &self,
        prepared: &DisplayScanoutGroupRegistryPreparedBatch,
    ) -> Result<(), DisplayScanoutGroupRegistryError> {
        if self.device != prepared.device || self.device_generation != prepared.device_generation {
            return Err(DisplayScanoutGroupRegistryError::DeviceScopeMismatch);
        }
        for replacement in &prepared.replacements {
            let group = replacement.next.group();
            if group.device() != self.device || group.device_generation() != self.device_generation
            {
                return Err(DisplayScanoutGroupRegistryError::DeviceScopeMismatch);
            }
            match (
                self.memberships.get(&group),
                replacement.expected_transition,
            ) {
                (None, None) => {}
                (Some(current), Some(expected)) if current.transition() == expected => {
                    if replacement.next.transition().sequence() <= expected.sequence() {
                        return Err(DisplayScanoutGroupRegistryError::NonAdvancingTransition {
                            current: expected.sequence(),
                            next: replacement.next.transition().sequence(),
                        });
                    }
                }
                (None, Some(_)) => {
                    return Err(DisplayScanoutGroupRegistryError::ExpectedMembershipMissing);
                }
                (Some(_), None) => {
                    return Err(DisplayScanoutGroupRegistryError::UnexpectedExistingMembership);
                }
                (Some(current), Some(expected)) => {
                    return Err(DisplayScanoutGroupRegistryError::StaleExpectedTransition {
                        expected: expected.sequence(),
                        actual: current.transition().sequence(),
                    });
                }
            }
        }
        Ok(())
    }

    /// Consumes a prevalidated batch. All validation and allocation occurred
    /// during preparation; this serialized mutation performs no fallible work.
    pub(crate) fn commit_prepared_memberships_batch(
        &mut self,
        mut prepared: DisplayScanoutGroupRegistryPreparedBatch,
    ) -> Vec<DisplayScanoutGroupMembership> {
        debug_assert_eq!(self.device, prepared.device);
        debug_assert_eq!(self.device_generation, prepared.device_generation);
        for replacement in prepared.replacements {
            if let Some(old) = self
                .memberships
                .insert(replacement.next.group(), replacement.next)
            {
                prepared.previous.push(old);
            }
        }
        prepared.previous
    }

    /// Compatibility entry point for callers that do not coordinate other
    /// resource owners. Publication uses the explicit prepare/commit pair.
    pub(crate) fn replace_memberships_batch(
        &mut self,
        replacements: Vec<DisplayScanoutGroupMembershipReplacement>,
    ) -> Result<Vec<DisplayScanoutGroupMembership>, DisplayScanoutGroupRegistryBatchError> {
        let prepared = self.prepare_memberships_batch(replacements)?;
        Ok(self.commit_prepared_memberships_batch(prepared))
    }
}

/// Fully validated membership update with all map and return-buffer capacity
/// reserved. It is intentionally crate-private so only the serialized owner
/// can consume it between preparation and commit.
#[derive(Debug)]
pub struct DisplayScanoutGroupRegistryPreparedBatch {
    device: DrmDeviceIdentity,
    device_generation: u64,
    replacements: Vec<DisplayScanoutGroupMembershipReplacement>,
    previous: Vec<DisplayScanoutGroupMembership>,
}

/// Exact membership snapshots reserved for a group-level retirement commit.
#[derive(Debug)]
pub(crate) struct DisplayScanoutGroupRegistryPreparedRetirement {
    device: DrmDeviceIdentity,
    device_generation: u64,
    expected: Vec<DisplayScanoutGroupMembership>,
    retired: Vec<DisplayScanoutGroupMembership>,
}

/// One compare-and-replace operation within a membership batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayScanoutGroupMembershipReplacement {
    expected_transition: Option<DisplayTransitionIdentity>,
    next: DisplayScanoutGroupMembership,
}

impl DisplayScanoutGroupMembershipReplacement {
    pub const fn new(
        expected_transition: Option<DisplayTransitionIdentity>,
        next: DisplayScanoutGroupMembership,
    ) -> Self {
        Self {
            expected_transition,
            next,
        }
    }
    pub const fn expected_transition(&self) -> Option<DisplayTransitionIdentity> {
        self.expected_transition
    }
    pub fn next(&self) -> &DisplayScanoutGroupMembership {
        &self.next
    }
}

/// A rejected batch retains all candidate memberships for explicit recovery.
#[derive(Debug)]
pub struct DisplayScanoutGroupRegistryBatchError {
    failure: DisplayScanoutGroupRegistryError,
    replacements: Vec<DisplayScanoutGroupMembershipReplacement>,
}

impl DisplayScanoutGroupRegistryBatchError {
    pub const fn failure(&self) -> DisplayScanoutGroupRegistryError {
        self.failure
    }
    pub fn into_replacements(self) -> Vec<DisplayScanoutGroupMembershipReplacement> {
        self.replacements
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayScanoutGroupRegistryError {
    InvalidDeviceGeneration,
    DeviceScopeMismatch,
    ExpectedMembershipMissing,
    UnexpectedExistingMembership,
    StaleExpectedTransition { expected: u64, actual: u64 },
    NonAdvancingTransition { current: u64, next: u64 },
    CapacityReservationFailed,
    DuplicateGroup(DisplayScanoutGroupIdentity),
    MembershipsStillActive,
    MembershipMismatch,
    MembershipHasMultipleMembers { members: usize },
}

impl std::fmt::Display for DisplayScanoutGroupRegistryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidDeviceGeneration => {
                formatter.write_str("scanout group registry requires a non-zero device generation")
            }
            Self::DeviceScopeMismatch => formatter
                .write_str("scanout group membership belongs to another device incarnation"),
            Self::ExpectedMembershipMissing => {
                formatter.write_str("expected scanout group membership is missing")
            }
            Self::UnexpectedExistingMembership => {
                formatter.write_str("scanout group membership already exists")
            }
            Self::StaleExpectedTransition { expected, actual } => write!(
                formatter,
                "scanout membership compare-and-replace expected transition {expected}, current transition is {actual}"
            ),
            Self::NonAdvancingTransition { current, next } => write!(
                formatter,
                "scanout membership transition sequence must advance beyond {current}, got {next}"
            ),
            Self::DuplicateGroup(group) => write!(
                formatter,
                "scanout membership batch repeats CRTC {}",
                group.crtc().raw()
            ),
            Self::CapacityReservationFailed => {
                formatter.write_str("unable to reserve scanout group registry capacity")
            }
            Self::MembershipsStillActive => {
                formatter.write_str("scanout group memberships must be retired before device close")
            }
            Self::MembershipMismatch => {
                formatter.write_str("scanout group membership changed before retirement")
            }
            Self::MembershipHasMultipleMembers { members } => write!(
                formatter,
                "scanout group has {members} logical consumers and requires group-level detach"
            ),
        }
    }
}

impl std::error::Error for DisplayScanoutGroupRegistryError {}

impl std::fmt::Display for DisplayScanoutGroupRegistryBatchError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "scanout membership batch rejected: {:?}",
            self.failure
        )
    }
}
impl std::error::Error for DisplayScanoutGroupRegistryBatchError {}
