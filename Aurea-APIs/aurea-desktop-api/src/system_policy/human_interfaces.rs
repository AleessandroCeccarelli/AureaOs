// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Immutable rules for the canonical Aurea Human Interfaces design language.

use super::{DomainOwner, OwnershipRule};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HumanInterfacesRule {
    /// Semantic design tokens are defined and versioned by Human Interfaces.
    CanonicalSemanticTokens,
    /// Components resolve roles instead of embedding private system-wide values.
    ResolveRolesNotLiterals,
    /// Color, geometry, material and motion tokens share one coherent release.
    CoherentTokenGeneration,
    /// Accessibility constraints take precedence over decorative styling.
    AccessibilityOverridesWin,
    /// Applications may extend content styling but cannot replace system chrome.
    AppContentExtensionsOnly,
    /// Token identifiers remain stable within a compatible contract version.
    StableSemanticIdentifiers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanInterfacesPolicy {
    ownership: OwnershipRule,
    rules: [HumanInterfacesRule; 6],
}

impl HumanInterfacesPolicy {
    pub(crate) const fn aureaos() -> Self {
        Self {
            ownership: OwnershipRule::new("human-interfaces", DomainOwner::HumanInterfaces, false),
            rules: [
                HumanInterfacesRule::CanonicalSemanticTokens,
                HumanInterfacesRule::ResolveRolesNotLiterals,
                HumanInterfacesRule::CoherentTokenGeneration,
                HumanInterfacesRule::AccessibilityOverridesWin,
                HumanInterfacesRule::AppContentExtensionsOnly,
                HumanInterfacesRule::StableSemanticIdentifiers,
            ],
        }
    }

    pub const fn ownership(&self) -> OwnershipRule { self.ownership }
    pub const fn rules(&self) -> &[HumanInterfacesRule; 6] { &self.rules }
}
