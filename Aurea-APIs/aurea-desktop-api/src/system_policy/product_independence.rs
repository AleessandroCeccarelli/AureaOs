// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Product and architectural independence rules for AureaOS.

use super::{DomainOwner, OwnershipRule};

/// Normative rules separating AureaOS product authority from its technical
/// foundation and from external operating-system product conventions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductIndependenceRule {
    /// Linux/Fedora supplies selected foundational mechanisms, not product direction.
    FoundationIsNotProductAuthority,
    /// AureaOS owns product behavior, policy, lifecycle and user experience.
    AureaOsOwnsProductDecisions,
    /// Other operating systems are research references, never normative authorities.
    ExternalProductsAreReferencesOnly,
    /// Feature parity with another operating system is not a product requirement.
    NoParityDrivenRoadmap,
    /// Platform mechanisms are isolated behind AureaOS-owned adapters and contracts.
    PlatformMechanismsBehindAureaAdapters,
    /// Technology is selected against AureaOS requirements, not ecosystem fashion.
    ChooseTechnologyByAureaRequirements,
    /// User outcomes and coherent product behavior take precedence over inherited conventions.
    UserOutcomeOverInheritedConventions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProductIndependencePolicy {
    ownership: OwnershipRule,
    rules: [ProductIndependenceRule; 7],
}

impl ProductIndependencePolicy {
    pub(crate) const fn aureaos() -> Self {
        Self {
            ownership: OwnershipRule::new("product_direction", DomainOwner::SystemPolicy, false),
            rules: [
                ProductIndependenceRule::FoundationIsNotProductAuthority,
                ProductIndependenceRule::AureaOsOwnsProductDecisions,
                ProductIndependenceRule::ExternalProductsAreReferencesOnly,
                ProductIndependenceRule::NoParityDrivenRoadmap,
                ProductIndependenceRule::PlatformMechanismsBehindAureaAdapters,
                ProductIndependenceRule::ChooseTechnologyByAureaRequirements,
                ProductIndependenceRule::UserOutcomeOverInheritedConventions,
            ],
        }
    }

    pub const fn ownership(&self) -> OwnershipRule { self.ownership }
    pub const fn rules(&self) -> &[ProductIndependenceRule; 7] { &self.rules }
}
