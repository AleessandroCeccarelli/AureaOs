// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Legal lifecycle states for a device route transition.

/// State of the one transition admitted by a device slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayTransitionState {
    /// Immutable route plan captured; no KMS request has been submitted.
    Prepared,
    /// KMS accepted the request; the slot must remain occupied.
    Submitted,
    /// Matching KMS completion was correlated with the captured identities.
    Confirmed,
    /// Display published the complete replacement route snapshot.
    Published,
    /// Superseded resources are waiting for their retirement boundaries.
    Retiring,
    /// All resources belonging to the replaced routes reached retirement.
    Completed,
    /// An invariant or completion problem requires fail-closed retention.
    Unresolved,
}
