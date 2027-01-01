// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Immutable rules for fonts, shaping resources, emoji and fallback.

use super::{DomainOwner, OwnershipRule};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypographyRule {
    /// The AureaOS Font Service is the only authority for installed resources.
    SystemCatalogOnly,
    /// Applications request semantic roles or an explicit installed family.
    RequestSemanticRole,
    /// Missing families, faces and glyphs are resolved centrally.
    SystemResolvedFallback,
    /// Emoji source, presentation role and fallback are system-owned.
    SystemEmojiAuthority,
    /// App-bundled faces are explicit, private resources for app content only.
    DeclaredPrivateContentFonts,
    /// Host distribution font repositories and host fontconfig are not sources.
    NoHostRepositoryDiscovery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypographyPolicy {
    ownership: OwnershipRule,
    rules: [TypographyRule; 6],
}

impl TypographyPolicy {
    pub(crate) const fn aureaos() -> Self {
        Self {
            ownership: OwnershipRule::new("typography", DomainOwner::FontService, false),
            rules: [
                TypographyRule::SystemCatalogOnly,
                TypographyRule::RequestSemanticRole,
                TypographyRule::SystemResolvedFallback,
                TypographyRule::SystemEmojiAuthority,
                TypographyRule::DeclaredPrivateContentFonts,
                TypographyRule::NoHostRepositoryDiscovery,
            ],
        }
    }

    pub const fn ownership(&self) -> OwnershipRule { self.ownership }
    pub const fn rules(&self) -> &[TypographyRule; 6] { &self.rules }
}
