// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Normative application-consumption rules.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationRule {
    /// Consume shared system providers instead of creating parallel authorities.
    ConsumeCanonicalProviders,
    /// Prefer semantic roles over hard-coded system visual values.
    UseSemanticRoles,
    /// Never scan host resources to build private system-wide catalogs.
    NoPrivateSystemCatalogs,
    /// Never treat cached snapshots or UI state as authorization.
    CacheIsNotAuthority,
    /// Local overrides are limited to explicitly declared app-owned content.
    OverridesMustBeScoped,
    /// Unavailable provider state is surfaced; apps do not silently substitute
    /// another system authority or a distribution-level resource repository.
    NoUntrackedFallbackSources,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplicationConsumptionPolicy {
    rules: [ApplicationRule; 6],
}

impl ApplicationConsumptionPolicy {
    pub(crate) const fn aureaos() -> Self {
        Self {
            rules: [
                ApplicationRule::ConsumeCanonicalProviders,
                ApplicationRule::UseSemanticRoles,
                ApplicationRule::NoPrivateSystemCatalogs,
                ApplicationRule::CacheIsNotAuthority,
                ApplicationRule::OverridesMustBeScoped,
                ApplicationRule::NoUntrackedFallbackSources,
            ],
        }
    }

    pub const fn rules(&self) -> &[ApplicationRule; 6] { &self.rules }
}
