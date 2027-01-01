// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Immutable rules for system appearance and visual identity.

use super::{DomainOwner, OwnershipRule};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppearanceRule {
    /// Theme, resolved scheme, palette, contrast, motion and transparency come
    /// from the system Appearance provider.
    ConsumeSystemSnapshot,
    /// Semantic roles resolve through the canonical Human Interfaces tokens.
    ResolveSemanticTokens,
    /// An app may define local content styling but cannot replace system chrome.
    LocalContentOnly,
    /// Respect accessibility overrides even when app-local styling differs.
    AccessibilityAlwaysWins,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppearancePolicy {
    ownership: OwnershipRule,
    rules: [AppearanceRule; 4],
}

impl AppearancePolicy {
    pub(crate) const fn aureaos() -> Self {
        Self {
            ownership: OwnershipRule::new("appearance", DomainOwner::AppearanceService, false),
            rules: [
                AppearanceRule::ConsumeSystemSnapshot,
                AppearanceRule::ResolveSemanticTokens,
                AppearanceRule::LocalContentOnly,
                AppearanceRule::AccessibilityAlwaysWins,
            ],
        }
    }

    pub const fn ownership(&self) -> OwnershipRule { self.ownership }
    pub const fn rules(&self) -> &[AppearanceRule; 4] { &self.rules }
}
