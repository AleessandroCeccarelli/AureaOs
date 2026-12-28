// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Legal lifecycle states for a device route transition.

/// State of the one transition admitted by a device slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayTransitionState {
    /// Immutable route plan admitted to the slot; resources are not prepared yet.
    Planned,
    /// All replacement resources are prepared and retained; active resources are untouched.
    Prepared,
    /// KMS accepted the request; the slot must remain occupied.
    Submitted,
    /// Matching KMS completion was correlated with the captured identities.
    Confirmed,
    /// Display published the complete replacement route snapshot.
    Published,
    /// Both framebuffer and mode-blob ownership transfers have committed.
    /// Retirement may begin only after this accounting boundary.
    ResourcesCommitted,
    /// Superseded resources are waiting for their retirement boundaries.
    Retiring,
    /// All resources belonging to the replaced routes reached retirement.
    Completed,
    /// An invariant or completion problem requires fail-closed retention.
    Unresolved,
}
