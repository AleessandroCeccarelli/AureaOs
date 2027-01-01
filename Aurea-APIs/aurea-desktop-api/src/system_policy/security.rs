// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Immutable baseline security rules for every system service.

use super::{DomainOwner, OwnershipRule};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityRule {
    /// Unknown, missing or unavailable policy means deny.
    DenyByDefault,
    /// A manifest declaration is not a permission grant.
    DeclarationIsNotGrant,
    /// Identity must be derived from a trusted installed application and session.
    TrustedInstalledIdentity,
    /// Grant state is read from authoritative storage at operation time.
    RecheckGrantAtOperation,
    /// Consent must be explicit, attributable and fail closed.
    ExplicitSystemConsent,
    /// Revocation and session expiry must affect subsequent operations.
    RevocationIsAuthoritative,
    /// Resource limits and input validation apply before allocation or delegation.
    ValidateAndBoundEveryRequest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecurityPolicy {
    ownership: OwnershipRule,
    rules: [SecurityRule; 7],
}

impl SecurityPolicy {
    pub(crate) const fn aureaos() -> Self {
        Self {
            ownership: OwnershipRule::new("security", DomainOwner::PermissionBroker, false),
            rules: [
                SecurityRule::DenyByDefault,
                SecurityRule::DeclarationIsNotGrant,
                SecurityRule::TrustedInstalledIdentity,
                SecurityRule::RecheckGrantAtOperation,
                SecurityRule::ExplicitSystemConsent,
                SecurityRule::RevocationIsAuthoritative,
                SecurityRule::ValidateAndBoundEveryRequest,
            ],
        }
    }

    pub const fn ownership(&self) -> OwnershipRule { self.ownership }
    pub const fn rules(&self) -> &[SecurityRule; 7] { &self.rules }
}
