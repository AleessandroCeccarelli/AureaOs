// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validated logical consumers of one physical CRTC scanout owner.

use std::collections::HashSet;

use aurea_drm::{DrmConnectorId, DrmCrtcId, DrmDisplayMode};

use crate::{DisplayOutputId, DisplayScanoutGroupIdentity, DisplayTransitionIdentity};

/// One logical output consuming a physical CRTC scanout group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayScanoutGroupMember {
    connector: DrmConnectorId,
    output: DisplayOutputId,
    output_generation: u64,
}

impl DisplayScanoutGroupMember {
    pub const fn new(
        connector: DrmConnectorId,
        output: DisplayOutputId,
        output_generation: u64,
    ) -> Self {
        Self {
            connector,
            output,
            output_generation,
        }
    }

    pub const fn connector(self) -> DrmConnectorId {
        self.connector
    }
    pub const fn output(self) -> DisplayOutputId {
        self.output
    }
    pub const fn output_generation(self) -> u64 {
        self.output_generation
    }
}

/// Immutable membership snapshot for one device incarnation and physical CRTC.
///
/// This value owns no framebuffer, mode blob, plane reservation or kernel
/// handle. It is the authoritative logical-consumer set stored by
/// `DisplayScanoutGroupRegistry` and consumed by Display's group-aware
/// publication and retirement coordinators.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayScanoutGroupMembership {
    group: DisplayScanoutGroupIdentity,
    transition: DisplayTransitionIdentity,
    mode: DrmDisplayMode,
    clone_group: Option<u64>,
    members: Vec<DisplayScanoutGroupMember>,
}

impl DisplayScanoutGroupMembership {
    pub fn new(
        group: DisplayScanoutGroupIdentity,
        transition: DisplayTransitionIdentity,
        mode: DrmDisplayMode,
        clone_group: Option<u64>,
        mut members: Vec<DisplayScanoutGroupMember>,
    ) -> Result<Self, DisplayScanoutGroupMembershipError> {
        if group.device() != transition.device()
            || group.device_generation() != transition.device_generation()
        {
            return Err(DisplayScanoutGroupMembershipError::TransitionIdentityMismatch);
        }
        if clone_group == Some(0) {
            return Err(DisplayScanoutGroupMembershipError::InvalidCloneGroup);
        }
        if members.is_empty() {
            return Err(DisplayScanoutGroupMembershipError::Empty);
        }

        let mut connectors = HashSet::with_capacity(members.len());
        let mut outputs = HashSet::with_capacity(members.len());
        for member in &members {
            if member.output_generation == 0 {
                return Err(
                    DisplayScanoutGroupMembershipError::InvalidOutputGeneration {
                        output: member.output,
                    },
                );
            }
            if !connectors.insert(member.connector) {
                return Err(DisplayScanoutGroupMembershipError::DuplicateConnector {
                    connector: member.connector,
                });
            }
            if !outputs.insert(member.output) {
                return Err(DisplayScanoutGroupMembershipError::DuplicateOutput {
                    output: member.output,
                });
            }
        }
        if members.len() > 1 && clone_group.is_none() {
            return Err(DisplayScanoutGroupMembershipError::MissingCloneGroup);
        }
        members.sort_by_key(|member| member.connector);

        Ok(Self {
            group,
            transition,
            mode,
            clone_group,
            members,
        })
    }

    pub const fn group(&self) -> DisplayScanoutGroupIdentity {
        self.group
    }
    pub const fn transition(&self) -> DisplayTransitionIdentity {
        self.transition
    }
    pub const fn crtc(&self) -> DrmCrtcId {
        self.group.crtc()
    }
    pub const fn mode(&self) -> DrmDisplayMode {
        self.mode
    }
    pub const fn clone_group(&self) -> Option<u64> {
        self.clone_group
    }
    pub fn members(&self) -> &[DisplayScanoutGroupMember] {
        &self.members
    }
    pub fn member_count(&self) -> usize {
        self.members.len()
    }
    pub fn is_clone(&self) -> bool {
        self.members.len() > 1
    }
    pub fn contains_output(&self, output: DisplayOutputId, generation: u64) -> bool {
        self.members
            .iter()
            .any(|member| member.output == output && member.output_generation == generation)
    }
}

/// A membership snapshot that cannot safely describe one physical scanout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayScanoutGroupMembershipError {
    Empty,
    TransitionIdentityMismatch,
    InvalidCloneGroup,
    MissingCloneGroup,
    InvalidOutputGeneration { output: DisplayOutputId },
    DuplicateConnector { connector: DrmConnectorId },
    DuplicateOutput { output: DisplayOutputId },
}

impl std::fmt::Display for DisplayScanoutGroupMembershipError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => formatter.write_str("scanout group has no logical consumers"),
            Self::TransitionIdentityMismatch => formatter.write_str(
                "scanout group identity does not match the transition device incarnation",
            ),
            Self::InvalidCloneGroup => formatter.write_str("clone-group ID zero is reserved"),
            Self::MissingCloneGroup => {
                formatter.write_str("multiple scanout consumers require an explicit clone-group ID")
            }
            Self::InvalidOutputGeneration { output } => write!(
                formatter,
                "output {} has an invalid zero generation",
                output.raw()
            ),
            Self::DuplicateConnector { connector } => write!(
                formatter,
                "scanout membership repeats connector {connector:?}"
            ),
            Self::DuplicateOutput { output } => write!(
                formatter,
                "scanout membership repeats output {}",
                output.raw()
            ),
        }
    }
}

impl std::error::Error for DisplayScanoutGroupMembershipError {}
