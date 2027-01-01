// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed failures for physical scanout group membership binding.

use super::resources::DisplayPreparedPhysicalScanoutGroupError;

/// Failure while resolving the unique published membership for a physical CRTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPhysicalScanoutGroupBindingError {
    MissingMembership,
    AmbiguousMembership,
    Physical(DisplayPreparedPhysicalScanoutGroupError),
}

impl std::fmt::Display for DisplayPhysicalScanoutGroupBindingError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingMembership => formatter.write_str(
                "no published membership replacement matches the prepared physical CRTC",
            ),
            Self::AmbiguousMembership => formatter.write_str(
                "multiple published membership replacements match the prepared physical CRTC",
            ),
            Self::Physical(error) => {
                write!(formatter, "physical membership binding failed: {error}")
            }
        }
    }
}

impl std::error::Error for DisplayPhysicalScanoutGroupBindingError {}

/// Failure while binding a complete physical scanout preparation batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPhysicalScanoutGroupBatchBindingError {
    TransitionMismatch,
    DuplicatePhysicalGroup,
    Group(DisplayPhysicalScanoutGroupBindingError),
}

impl std::fmt::Display for DisplayPhysicalScanoutGroupBatchBindingError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TransitionMismatch => formatter
                .write_str("physical scanout batch contains a group from another transition"),
            Self::DuplicatePhysicalGroup => {
                formatter.write_str("physical scanout batch contains the same CRTC more than once")
            }
            Self::Group(error) => {
                write!(formatter, "physical scanout group binding failed: {error}")
            }
        }
    }
}

impl std::error::Error for DisplayPhysicalScanoutGroupBatchBindingError {}

/// Ownership-preserving failure while assembling the complete published group set.
pub enum DisplayPhysicalScanoutGroupSetPreparationFailure {
    Binding {
        source: DisplayPhysicalScanoutGroupBatchBindingError,
        bound: Vec<crate::DisplayPreparedKmsScanoutGroup>,
        unbound: Vec<super::resources::DisplayPreparedPhysicalScanoutGroup>,
        memberships: Vec<crate::DisplayScanoutGroupMembershipReplacement>,
    },
    Set {
        source: crate::DisplayPreparedKmsScanoutGroupSetError,
        groups: Vec<crate::DisplayPreparedKmsScanoutGroup>,
        memberships: Vec<crate::DisplayScanoutGroupMembershipReplacement>,
    },
}

impl std::fmt::Display for DisplayPhysicalScanoutGroupSetPreparationFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Binding {
                source,
                bound,
                unbound,
                ..
            } => write!(
                formatter,
                "published scanout group binding failed ({source}); {} groups bound and {} physical groups remain unbound",
                bound.len(),
                unbound.len(),
            ),
            Self::Set { source, groups, .. } => write!(
                formatter,
                "published scanout group set validation failed ({source}); {} bound groups retained",
                groups.len(),
            ),
        }
    }
}

impl std::error::Error for DisplayPhysicalScanoutGroupSetPreparationFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Binding { source, .. } => Some(source),
            Self::Set { source, .. } => Some(source),
        }
    }
}
