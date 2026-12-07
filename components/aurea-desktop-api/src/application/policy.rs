// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — permission policy evaluation
// Copyright (C) 2026 Alessandro Ceccarelli

//! Deterministic, storage-independent permission policy evaluation.
//!
//! This module does not authenticate D-Bus peers, display consent UI, create
//! grants or authorize privileged operations. It only classifies a request
//! against trusted installed-manifest metadata and explicit policy rules.

use std::collections::HashMap;

use super::{
    ApplicationCapability, AuthenticatedApplication, CapabilityRequest,
    CapabilityRequestError, PermissionScope,
};

/// Policy assigned to a single application capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityRule {
    /// Reject requests for this capability.
    Deny,
    /// Require an explicit decision in an AureaOS-owned consent surface.
    RequireUserConsent,
    /// Eligible for automatic grant creation by a trusted broker.
    ///
    /// Persistent requests still require explicit user consent. This rule
    /// alone never creates a grant.
    AllowWithoutConsent,
}

/// Result of policy classification. None of these values is a grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyOutcome {
    Denied,
    RequiresUserConsent,
    AutoGrantEligible,
}

/// Errors returned while classifying a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyEvaluationError {
    InvalidRequest(CapabilityRequestError),
}

/// Capability policy with deny-by-default behavior.
///
/// Unconfigured capabilities require user consent. An application must also
/// declare the requested capability in its trusted installed manifest.
#[derive(Debug, Clone, Default)]
pub struct CapabilityPolicy {
    rules: HashMap<ApplicationCapability, CapabilityRule>,
}

impl CapabilityPolicy {
    /// Creates a policy with no automatic grants and no explicit denials.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the platform administrator's rule for a capability.
    pub fn set_rule(
        &mut self,
        capability: ApplicationCapability,
        rule: CapabilityRule,
    ) {
        self.rules.insert(capability, rule);
    }

    /// Removes an explicit rule, returning the capability to consent-required.
    pub fn remove_rule(&mut self, capability: ApplicationCapability) {
        self.rules.remove(&capability);
    }

    /// Returns whether an already-issued grant remains eligible under the
    /// current policy and trusted installed-manifest metadata.
    ///
    /// This does not inspect grant storage. The broker must also verify the
    /// grant's owner, scope, expiry and revocation state for each operation.
    pub fn permits_existing_grant(
        &self,
        caller: &AuthenticatedApplication,
        capability: ApplicationCapability,
    ) -> bool {
        caller.declares(capability)
            && self.rules.get(&capability) != Some(&CapabilityRule::Deny)
    }

    /// Classifies a request using only trusted caller metadata and policy.
    ///
    /// A capability absent from the installed manifest is denied even if an
    /// administrator configured an automatic-grant rule for that capability.
    /// Persistent grants always require explicit user consent.
    pub fn evaluate(
        &self,
        caller: &AuthenticatedApplication,
        request: &CapabilityRequest,
    ) -> Result<PolicyOutcome, PolicyEvaluationError> {
        request
            .validate()
            .map_err(PolicyEvaluationError::InvalidRequest)?;

        if !caller.declares(request.capability) {
            return Ok(PolicyOutcome::Denied);
        }

        let rule = self
            .rules
            .get(&request.capability)
            .copied()
            .unwrap_or(CapabilityRule::RequireUserConsent);

        let outcome = match rule {
            CapabilityRule::Deny => PolicyOutcome::Denied,
            CapabilityRule::RequireUserConsent => PolicyOutcome::RequiresUserConsent,
            CapabilityRule::AllowWithoutConsent
                if request.scope == PermissionScope::Persistent =>
            {
                PolicyOutcome::RequiresUserConsent
            }
            CapabilityRule::AllowWithoutConsent => PolicyOutcome::AutoGrantEligible,
        };

        Ok(outcome)
    }
}
