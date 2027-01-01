// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — permission policy evaluation
// Copyright (C) 2027 Alessandro Ceccarelli

//! Immutable, deterministic and storage-independent capability policy.
//!
//! The builder is mutable only while a trusted system process assembles the
//! policy. Once built, the policy exposes no mutation API. Grant storage and
//! consent decisions remain separate, mutable runtime state.

use std::collections::HashMap;

use super::{
    ApplicationCapability, AuthenticatedApplication, CapabilityRequest, CapabilityRequestError,
    PermissionScope,
};

/// Policy assigned to a single application capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityRule {
    /// Reject requests for this capability.
    Deny,
    /// Require an explicit decision in an AureaOS-owned consent surface.
    RequireUserConsent,
    /// Eligible for automatic session-grant creation by a trusted broker.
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

/// Errors while assembling a trusted immutable policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyBuildError {
    DuplicateCapability,
    EmptyPolicy,
}

/// Mutable only during trusted policy assembly. A builder is consumed by
/// build(), so it cannot mutate a policy already handed to a broker.
#[derive(Debug, Clone, Default)]
pub struct CapabilityPolicyBuilder {
    rules: HashMap<ApplicationCapability, CapabilityRule>,
}

impl CapabilityPolicyBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds exactly one rule for a capability. Duplicate definitions are
    /// rejected rather than silently using whichever service initialized last.
    pub fn add_rule(
        &mut self,
        capability: ApplicationCapability,
        rule: CapabilityRule,
    ) -> Result<&mut Self, PolicyBuildError> {
        if self.rules.contains_key(&capability) {
            return Err(PolicyBuildError::DuplicateCapability);
        }
        self.rules.insert(capability, rule);
        Ok(self)
    }

    /// Freezes the assembled rules into a read-only policy value.
    pub fn build(self) -> Result<CapabilityPolicy, PolicyBuildError> {
        if self.rules.is_empty() {
            return Err(PolicyBuildError::EmptyPolicy);
        }
        Ok(CapabilityPolicy { rules: self.rules })
    }
}

/// Immutable capability policy with consent-required behavior for every
/// capability not explicitly listed. Its internal map is private and no
/// mutation methods or mutable references are exposed.
#[derive(Debug, Clone)]
pub struct CapabilityPolicy {
    rules: HashMap<ApplicationCapability, CapabilityRule>,
}

impl CapabilityPolicy {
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

        let rule = self.rules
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

/// Canonical policy used by every AureaOS permission broker. Unlisted
/// capabilities require explicit user consent; they are never implicitly
/// auto-granted. The static is initialized once and then shared read-only.
pub static AUREAOS_CAPABILITY_POLICY: std::sync::LazyLock<CapabilityPolicy> =
    std::sync::LazyLock::new(|| {
        let mut builder = CapabilityPolicyBuilder::new();
        builder
            .add_rule(
                ApplicationCapability::ClipboardWrite,
                CapabilityRule::AllowWithoutConsent,
            )
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(
                ApplicationCapability::ClipboardRead,
                CapabilityRule::RequireUserConsent,
            )
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(
                ApplicationCapability::AppearanceRead,
                CapabilityRule::AllowWithoutConsent,
            )
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(
                ApplicationCapability::AppearanceControl,
                CapabilityRule::RequireUserConsent,
            )
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(
                ApplicationCapability::FontCatalogRead,
                CapabilityRule::AllowWithoutConsent,
            )
            .expect("canonical capability policy has unique rules");
        builder
            .build()
            .expect("canonical capability policy is not empty")
    });
