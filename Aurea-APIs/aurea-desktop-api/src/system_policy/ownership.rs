// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Normative ownership boundaries for shared system domains.

/// Authoritative owner of a system-wide domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DomainOwner {
    SystemPolicy,
    AppearanceService,
    FontService,
    HumanInterfaces,
    InputService,
    DisplayService,
    Compositor,
    PermissionBroker,
    TransportService,
    Application,
}

/// Ownership rule applied to a shared domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnershipRule {
    domain: &'static str,
    owner: DomainOwner,
    applications_may_override: bool,
}

impl OwnershipRule {
    pub(crate) const fn new(
        domain: &'static str,
        owner: DomainOwner,
        applications_may_override: bool,
    ) -> Self {
        Self { domain, owner, applications_may_override }
    }

    pub const fn domain(self) -> &'static str { self.domain }
    pub const fn owner(self) -> DomainOwner { self.owner }
    pub const fn applications_may_override(self) -> bool { self.applications_may_override }
}
