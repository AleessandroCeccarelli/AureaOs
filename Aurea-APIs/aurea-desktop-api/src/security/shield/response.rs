// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Deterministic response planning
// Copyright (C) 2026 Alessandro Ceccarelli

use super::{DetectionConfidence, SecurityEvent, SecuritySeverity, SecuritySubject};

/// Narrowest subject scope to which a proposed response may apply.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResponseScope {
    Operation,
    Process,
    Application,
    UserSession,
    Service,
    Host,
}

/// Proposed strategy. These are descriptions, not executable commands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResponseStrategy {
    Observe,
    Warn,
    DenyOperation,
    RestrictSubject,
    ContainSubject,
}

/// A deterministic, non-executable response recommendation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResponsePlan {
    strategy: ResponseStrategy,
    scope: ResponseScope,
    requires_authorization: bool,
    preserve_evidence: bool,
}

impl ResponsePlan {
    const fn new(
        strategy: ResponseStrategy,
        scope: ResponseScope,
        requires_authorization: bool,
    ) -> Self {
        Self {
            strategy,
            scope,
            requires_authorization,
            preserve_evidence: true,
        }
    }

    pub const fn strategy(self) -> ResponseStrategy {
        self.strategy
    }
    pub const fn scope(self) -> ResponseScope {
        self.scope
    }
    pub const fn requires_authorization(self) -> bool {
        self.requires_authorization
    }
    pub const fn preserve_evidence(self) -> bool {
        self.preserve_evidence
    }
}

/// Maps evidence strength and impact to a narrow response proposal.
///
/// Host-wide Lockdown is intentionally impossible here. It requires a
/// separate privileged policy and incident workflow, never a single event.
pub fn plan_response(event: &SecurityEvent) -> ResponsePlan {
    use DetectionConfidence::{Confirmed, High, Low, Moderate};
    use ResponseScope::{Operation, Process};
    use ResponseStrategy::{ContainSubject, DenyOperation, Observe, RestrictSubject, Warn};
    use SecuritySeverity::{
        Critical, High as HighSeverity, Informational, Low as LowSeverity, Medium,
    };

    match (event.severity(), event.confidence()) {
        (Informational, _) | (LowSeverity, Low) => ResponsePlan::new(Observe, Operation, false),
        (Medium, Low | Moderate) | (HighSeverity, Low | Moderate) => {
            ResponsePlan::new(Warn, Operation, false)
        }
        (Critical, Low | Moderate) => ResponsePlan::new(DenyOperation, Operation, false),
        (HighSeverity, High | Confirmed) => match event.subject() {
            SecuritySubject::Process(_) => ResponsePlan::new(RestrictSubject, Process, true),
            _ => ResponsePlan::new(Warn, Operation, false),
        },
        (Critical, High | Confirmed) => match event.subject() {
            SecuritySubject::Process(_) => ResponsePlan::new(ContainSubject, Process, false),
            _ => ResponsePlan::new(DenyOperation, Operation, false),
        },
        (Medium, High | Confirmed) | (LowSeverity, Moderate | High | Confirmed) => {
            ResponsePlan::new(Warn, Operation, false)
        }
    }
}
