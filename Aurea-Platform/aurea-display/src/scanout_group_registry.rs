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

/// Owns the current logical membership snapshot for each physical CRTC.
///
/// This registry owns values only. Concrete framebuffer guards remain in
/// DisplayFramebufferRegistry and CRTC mode blobs remain in DisplayActiveModeOwner.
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

    pub const fn device(&self) -> DrmDeviceIdentity { self.device }
    pub const fn device_generation(&self) -> u64 { self.device_generation }

    pub fn get(
        &self,
        identity: DisplayScanoutGroupIdentity,
    ) -> Option<&DisplayScanoutGroupMembership> {
        self.memberships.get(&identity)
    }

    pub fn iter(&self) -> impl Iterator<Item = &DisplayScanoutGroupMembership> {
        self.memberships.values()
    }

    pub fn len(&self) -> usize { self.memberships.len() }
    pub fn is_empty(&self) -> bool { self.memberships.is_empty() }

    /// Replaces one complete membership snapshot using compare-and-replace.
    ///
    /// expected_transition must be None for a new group, or the exact
    /// transition currently recorded for an existing group. The incoming
    /// transition sequence must advance monotonically. All validation and
    /// capacity reservation happen before the current snapshot is replaced.
    pub fn replace_membership(
        &mut self,
        expected_transition: Option<DisplayTransitionIdentity>,
        next: DisplayScanoutGroupMembership,
    ) -> Result<Option<DisplayScanoutGroupMembership>, DisplayScanoutGroupRegistryError> {
        let group = next.group();
        if group.device() != self.device
            || group.device_generation() != self.device_generation
        {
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
    /// Replaces several complete group snapshots as one registry transaction.
    /// Validation and capacity reservation finish before the first mutation.
    /// On rejection, the unchanged candidate batch is returned to the caller.
    pub fn replace_memberships_batch(
        &mut self,
        replacements: Vec<DisplayScanoutGroupMembershipReplacement>,
    ) -> Result<Vec<DisplayScanoutGroupMembership>, DisplayScanoutGroupRegistryBatchError> {
        let mut seen = std::collections::HashSet::with_capacity(replacements.len());
        let mut additions = 0usize;

        for replacement in &replacements {
            let next = &replacement.next;
            let group = next.group();
            if !seen.insert(group) {
                return Err(DisplayScanoutGroupRegistryBatchError {
                    failure: DisplayScanoutGroupRegistryError::DuplicateGroup(group),
                    replacements,
                });
            }
            if group.device() != self.device
                || group.device_generation() != self.device_generation
                || next.transition().device() != self.device
                || next.transition().device_generation() != self.device_generation
            {
                return Err(DisplayScanoutGroupRegistryBatchError {
                    failure: DisplayScanoutGroupRegistryError::DeviceScopeMismatch,
                    replacements,
                });
            }
            let current = self.memberships.get(&group);
            match (current, replacement.expected_transition) {
                (None, None) => additions += 1,
                (Some(current), Some(expected)) if current.transition() == expected => {
                    if next.transition().sequence() <= expected.sequence() {
                        return Err(DisplayScanoutGroupRegistryBatchError {
                            failure: DisplayScanoutGroupRegistryError::NonAdvancingTransition {
                                current: expected.sequence(),
                                next: next.transition().sequence(),
                            },
                            replacements,
                        });
                    }
                }
                (None, Some(_)) => return Err(DisplayScanoutGroupRegistryBatchError {
                    failure: DisplayScanoutGroupRegistryError::ExpectedMembershipMissing,
                    replacements,
                }),
                (Some(_), None) => return Err(DisplayScanoutGroupRegistryBatchError {
                    failure: DisplayScanoutGroupRegistryError::UnexpectedExistingMembership,
                    replacements,
                }),
                (Some(current), Some(expected)) => return Err(DisplayScanoutGroupRegistryBatchError {
                    failure: DisplayScanoutGroupRegistryError::StaleExpectedTransition {
                        expected: expected.sequence(),
                        actual: current.transition().sequence(),
                    },
                    replacements,
                }),
            }
        }

        if self.memberships.try_reserve(additions).is_err() {
            return Err(DisplayScanoutGroupRegistryBatchError {
                failure: DisplayScanoutGroupRegistryError::CapacityReservationFailed,
                replacements,
            });
        }

        let mut previous = Vec::with_capacity(replacements.len());
        for replacement in replacements {
            if let Some(old) = self.memberships.insert(replacement.next.group(), replacement.next) {
                previous.push(old);
            }
        }
        Ok(previous)
    }
}

/// One compare-and-replace operation within a membership batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayScanoutGroupMembershipReplacement {
    expected_transition: Option<DisplayTransitionIdentity>,
    next: DisplayScanoutGroupMembership,
}

impl DisplayScanoutGroupMembershipReplacement {
    pub const fn new(expected_transition: Option<DisplayTransitionIdentity>, next: DisplayScanoutGroupMembership) -> Self {
        Self { expected_transition, next }
    }
    pub const fn expected_transition(&self) -> Option<DisplayTransitionIdentity> {
        self.expected_transition
    }
    pub fn next(&self) -> &DisplayScanoutGroupMembership { &self.next }
}

/// A rejected batch retains all candidate memberships for explicit recovery.
#[derive(Debug)]
pub struct DisplayScanoutGroupRegistryBatchError {
    failure: DisplayScanoutGroupRegistryError,
    replacements: Vec<DisplayScanoutGroupMembershipReplacement>,
}

impl DisplayScanoutGroupRegistryBatchError {
    pub const fn failure(&self) -> DisplayScanoutGroupRegistryError { self.failure }
    pub fn into_replacements(self) -> Vec<DisplayScanoutGroupMembershipReplacement> { self.replacements }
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
}

impl std::fmt::Display for DisplayScanoutGroupRegistryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidDeviceGeneration => formatter.write_str("scanout group registry requires a non-zero device generation"),
            Self::DeviceScopeMismatch => formatter.write_str("scanout group membership belongs to another device incarnation"),
            Self::ExpectedMembershipMissing => formatter.write_str("expected scanout group membership is missing"),
            Self::UnexpectedExistingMembership => formatter.write_str("scanout group membership already exists"),
            Self::StaleExpectedTransition { expected, actual } => write!(formatter, "scanout membership compare-and-replace expected transition {expected}, current transition is {actual}"),
            Self::NonAdvancingTransition { current, next } => write!(formatter, "scanout membership transition sequence must advance beyond {current}, got {next}"),
            Self::DuplicateGroup(group) => write!(formatter, "scanout membership batch repeats CRTC {}", group.crtc().raw()),
            Self::CapacityReservationFailed => formatter.write_str("unable to reserve scanout group registry capacity"),
            Self::MembershipsStillActive => formatter.write_str("scanout group memberships must be retired before device close"),
        }
    }
}

impl std::error::Error for DisplayScanoutGroupRegistryError {}

impl std::fmt::Display for DisplayScanoutGroupRegistryBatchError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "scanout membership batch rejected: {:?}", self.failure)
    }
}
impl std::error::Error for DisplayScanoutGroupRegistryBatchError {}
