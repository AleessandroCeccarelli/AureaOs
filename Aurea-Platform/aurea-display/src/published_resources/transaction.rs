// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Errors from the coordinated published-resource ownership transaction.

use std::{error::Error, fmt};

use crate::{
    DisplayPublishedResourcePreflightError, DisplayScanoutGroupRegistryBatchError,
    DisplayScanoutGroupTransitionError, DisplayTransitionSlotError,
};

/// Failure from the runtime-owned framebuffer and mode-blob handoff.
///
/// Staging and commit variants report resources already transferred into the
/// runtime-owned recovery queues. Their errors are summaries, not resource owners.
#[derive(Debug)]
pub enum DisplayPublishedResourceTransactionError {
    TransitionSlot(DisplayTransitionSlotError),
    Preflight(DisplayPublishedResourcePreflightError),
    ScanoutGroupTransition(DisplayScanoutGroupTransitionError),
    ScanoutGroupRegistryUnavailable,
    /// The route-centric commit entry point cannot consume a group-owned bundle.
    GroupPreparedResourcesRequireGroupCommit,
    /// The active transition has no group-aware prepared resource bundle.
    GroupPreparedResourcesMissing,
    /// The active transition has no route-centric prepared resource bundle.
    RoutePreparedResourcesMissing,
    RecoveryCapacityUnavailable,
    ScanoutGroupRegistryBatch(DisplayScanoutGroupRegistryBatchError),
    Staging {
        failure: crate::DisplayPublishedResourceStagingFailure,
        unresolved_framebuffers: usize,
        unresolved_mode_blobs: usize,
        slot_error: Option<DisplayTransitionSlotError>,
    },
    Commit {
        failure: crate::DisplayPublishedResourceCommitFailure,
        pending_framebuffer_leases: usize,
        slot_error: Option<DisplayTransitionSlotError>,
    },
}

impl fmt::Display for DisplayPublishedResourceTransactionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TransitionSlot(error) => {
                write!(formatter, "published-resource transition rejected: {error}")
            }
            Self::Preflight(error) => {
                write!(formatter, "published-resource preflight rejected: {error}")
            }
            Self::ScanoutGroupTransition(error) => {
                write!(formatter, "scanout-group transition rejected: {error}")
            }
            Self::ScanoutGroupRegistryUnavailable => {
                formatter.write_str("scanout-group registry is unavailable for the active device")
            }
            Self::GroupPreparedResourcesRequireGroupCommit => formatter.write_str(
                "group-prepared scanout resources require the group-aware publication transaction",
            ),
            Self::GroupPreparedResourcesMissing => {
                formatter.write_str("active transition has no group-aware prepared scanout bundle")
            }
            Self::RoutePreparedResourcesMissing => formatter.write_str(
                "active transition has no route-centric prepared resource bundle",
            ),
            Self::RecoveryCapacityUnavailable => {
                formatter.write_str("unable to reserve Display ownership for published-resource recovery")
            }
            Self::ScanoutGroupRegistryBatch(error) => write!(
                formatter,
                "scanout-group membership batch rejected: {error}"
            ),
            Self::Staging { failure, unresolved_framebuffers, unresolved_mode_blobs, slot_error } => {
                write!(formatter, "published-resource staging failed ({failure:?}); {unresolved_framebuffers} framebuffer guard(s) and {unresolved_mode_blobs} mode blob(s) transferred to recovery")?;
                if let Some(slot_error) = slot_error {
                    write!(
                        formatter,
                        "; unable to mark transition unresolved: {slot_error}"
                    )?;
                }
                Ok(())
            }
            Self::Commit { failure, pending_framebuffer_leases, slot_error } => {
                write!(
                    formatter,
                    "published-resource commit failed: {failure:?}; {pending_framebuffer_leases} framebuffer lease(s) require reconciliation",
                )?;
                if let Some(slot_error) = slot_error {
                    write!(
                        formatter,
                        "; unable to mark transition unresolved: {slot_error}"
                    )?;
                }
                Ok(())
            }
        }
    }
}

impl Error for DisplayPublishedResourceTransactionError {}
