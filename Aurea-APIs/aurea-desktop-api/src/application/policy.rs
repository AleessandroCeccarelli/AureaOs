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
    MissingCapabilityRule(ApplicationCapability),
}

/// Errors while assembling a trusted immutable policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PolicyBuildError {
    DuplicateCapability,
    EmptyPolicy,
    MissingCapabilityRule,
}

/// Mutable only during trusted policy assembly. A builder is consumed by
/// build(), so it cannot mutate a policy already handed to a broker.
#[derive(Debug, Clone, Default)]
pub(crate) struct CapabilityPolicyBuilder {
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
        if ApplicationCapability::ALL
            .iter()
            .any(|capability| !self.rules.contains_key(capability))
        {
            return Err(PolicyBuildError::MissingCapabilityRule);
        }
        Ok(CapabilityPolicy { rules: self.rules })
    }
}

/// Immutable, exhaustive capability policy. Every capability in the API
/// vocabulary must have exactly one rule before the policy can be built.
/// Its internal map is private and no mutation methods or mutable references
/// are exposed.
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
            && matches!(
                self.rules.get(&capability),
                Some(CapabilityRule::RequireUserConsent | CapabilityRule::AllowWithoutConsent)
            )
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
            .ok_or(PolicyEvaluationError::MissingCapabilityRule(request.capability))?;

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

/// Canonical policy used by every AureaOS permission broker. Every API
/// capability has an explicit rule; adding a capability without updating this
/// policy makes construction fail. The static is initialized once and shared
/// read-only.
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
            .add_rule(ApplicationCapability::Notifications, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::WindowManagement, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::WorkspaceRead, CapabilityRule::AllowWithoutConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::FileRead, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::FileWrite, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::NetworkClient, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::AudioPlayback, CapabilityRule::AllowWithoutConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::AudioCapture, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::MicrophoneCapture, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::Camera, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::ScreenCapture, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::CredentialBroker, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::DeviceInformation, CapabilityRule::AllowWithoutConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::SecurityScan, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::AiInference, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::AiRemoteProcessing, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::AiActionProvider, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::ClipboardHistoryRead, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .add_rule(ApplicationCapability::ClipboardHistoryClear, CapabilityRule::RequireUserConsent)
            .expect("canonical capability policy has unique rules");
        builder
            .build()
            .expect("canonical capability policy is not empty")
    });
