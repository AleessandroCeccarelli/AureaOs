// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Runtime-facing errors for group-aware published-resource ownership transfer.

use crate::DisplayTransitionSlotError;

use super::{
    DisplayPublishedScanoutGroupCommitFailure, DisplayPublishedScanoutGroupStagingFailure,
};

#[derive(Debug)]
pub enum DisplayPublishedScanoutGroupTransactionError {
    TransitionSlot(DisplayTransitionSlotError),
    RuntimeBorrowed,
    ScanoutGroupRegistryUnavailable,
    GroupPreparedResourcesMissing,
    GenerationAuthorityMismatch,
    RecoveryCapacityUnavailable,
    Staging(DisplayPublishedScanoutGroupStagingFailure),
    Commit {
        failure: DisplayPublishedScanoutGroupCommitFailure,
        pending_framebuffer_leases: usize,
        slot_error: Option<DisplayTransitionSlotError>,
    },
}

impl std::fmt::Display for DisplayPublishedScanoutGroupTransactionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TransitionSlot(error) => write!(
                formatter,
                "group publication transition slot error: {error}"
            ),
            Self::RuntimeBorrowed => formatter
                .write_str("Display runtime is already borrowed during group publication commit"),
            Self::ScanoutGroupRegistryUnavailable => {
                formatter.write_str("group publication has no active scanout membership registry")
            }
            Self::GroupPreparedResourcesMissing => {
                formatter.write_str("active transition has no group-aware prepared scanout bundle")
            }
            Self::GenerationAuthorityMismatch => formatter.write_str(
                "group publication output or presentation-target generation is no longer active",
            ),
            Self::RecoveryCapacityUnavailable => formatter
                .write_str("unable to reserve runtime ownership for group publication recovery"),
            Self::Staging(error) => {
                write!(formatter, "group publication staging failed: {error:?}")
            }
            Self::Commit {
                failure,
                pending_framebuffer_leases,
                slot_error,
            } => write!(
                formatter,
                "group publication commit failed ({failure}); {pending_framebuffer_leases} framebuffer lease(s) require reconciliation; transition slot recovery: {slot_error:?}"
            ),
        }
    }
}

impl std::error::Error for DisplayPublishedScanoutGroupTransactionError {}
