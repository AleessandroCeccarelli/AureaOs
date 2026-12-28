// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Structured, resource-free diagnostics for Session teardown.

use aurea_session::SessionDeviceCloseFailure;

/// Lifecycle phase in which the Session registration became unresolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionTeardownPhase {
    DeviceRegistrationClose,
}

/// Owner responsible for the unresolved resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionResourceOwner {
    LibseatSession,
}

/// Outcome of the attempted operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionTeardownOutcome {
    Unresolved,
}

/// Whether the operation may be retried under the current backend contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionRetryability {
    NotRetryable,
}

/// One registration-level teardown issue. Contains no descriptor or libseat
/// handle and grants no operation against the underlying resource.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionTeardownIssue {
    pub registration_id: u64,
    pub phase: SessionTeardownPhase,
    pub owner: SessionResourceOwner,
    pub outcome: SessionTeardownOutcome,
    pub retryability: SessionRetryability,
    pub diagnostic: String,
}

/// Immutable aggregate snapshot for one Session teardown observation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionTeardownReport {
    pub issues: Vec<SessionTeardownIssue>,
}

impl SessionTeardownReport {
    pub fn from_close_failures(failures: Vec<SessionDeviceCloseFailure>) -> Self {
        Self {
            issues: failures
                .into_iter()
                .map(|failure| SessionTeardownIssue {
                    registration_id: failure.id,
                    phase: SessionTeardownPhase::DeviceRegistrationClose,
                    owner: SessionResourceOwner::LibseatSession,
                    outcome: SessionTeardownOutcome::Unresolved,
                    retryability: SessionRetryability::NotRetryable,
                    diagnostic: failure.diagnostic,
                })
                .collect(),
        }
    }

    pub fn is_resolved(&self) -> bool {
        self.issues.is_empty()
    }

    /// Produces a bounded-context-free diagnostic for the local owner.
    /// Callers must still apply the Shell boundary's separate size/redaction
    /// policy before forwarding any text outside the composition root.
    pub fn diagnostic_summary(&self) -> String {
        self.issues
            .iter()
            .map(|issue| {
                format!(
                    "registration {} ({:?}/{:?}, {:?}): {}",
                    issue.registration_id,
                    issue.phase,
                    issue.owner,
                    issue.retryability,
                    issue.diagnostic
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    }
}
