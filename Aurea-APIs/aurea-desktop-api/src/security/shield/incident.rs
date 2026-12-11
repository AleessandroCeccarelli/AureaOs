// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Security incident lifecycle
// Copyright (C) 2026 Alessandro Ceccarelli

/// Opaque identifier for a correlated security incident.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct IncidentId([u8; 16]);

impl IncidentId {
    pub fn new(bytes: [u8; 16]) -> Option<Self> {
        (!bytes.iter().all(|byte| *byte == 0)).then_some(Self(bytes))
    }

    pub const fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }
}

/// Explicit lifecycle state; closing an incident never implies that the
/// affected system or process is automatically trusted again.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IncidentLifecycleState {
    Open,
    Investigating,
    Contained,
    RemediationPendingApproval,
    Remediating,
    RecoveryVerification,
    Resolved,
    Reopened,
}
