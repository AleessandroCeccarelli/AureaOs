// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Errors from the coordinated published-resource ownership transaction.

use std::{error::Error, fmt};

use crate::{
    DisplayPublishedResourceCommitError, DisplayPublishedResourcePreflightError,
    DisplayPublishedResourceStagingError, DisplayScanoutGroupRegistryBatchError,
    DisplayScanoutGroupTransitionError, DisplayTransitionSlotError,
};

/// Failure from the runtime-owned framebuffer and mode-blob handoff.
///
/// Staging and commit variants retain their outstanding guards. Callers must
/// keep the returned error alive and route it to explicit recovery; dropping
/// it is not a successful rollback.
#[derive(Debug)]
pub enum DisplayPublishedResourceTransactionError {
    TransitionSlot(DisplayTransitionSlotError),
    Preflight(DisplayPublishedResourcePreflightError),
    ScanoutGroupTransition(DisplayScanoutGroupTransitionError),
    ScanoutGroupRegistryUnavailable,
    ScanoutGroupRegistryBatch(DisplayScanoutGroupRegistryBatchError),
    Staging {
        error: DisplayPublishedResourceStagingError,
        slot_error: Option<DisplayTransitionSlotError>,
    },
    Commit {
        error: DisplayPublishedResourceCommitError,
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
            Self::ScanoutGroupRegistryBatch(error) => write!(
                formatter,
                "scanout-group membership batch rejected: {error}"
            ),
            Self::Staging { error, slot_error } => {
                write!(formatter, "published-resource staging failed: {error}")?;
                if let Some(slot_error) = slot_error {
                    write!(
                        formatter,
                        "; unable to mark transition unresolved: {slot_error}"
                    )?;
                }
                Ok(())
            }
            Self::Commit { error, slot_error } => {
                write!(
                    formatter,
                    "published-resource commit failed: {:?}",
                    error.failure()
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
