// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Shared resource ownership and lifetime rules.

use super::{DomainOwner, OwnershipRule};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceRule {
    /// Hardware discovery and resource identity are owned by the relevant system service.
    SystemServiceOwnsDiscovery,
    /// Public identifiers are stable, opaque and independent of host paths.
    StableOpaqueIdentifiers,
    /// Large resources are immutable while a consumer holds a generation-bound handle.
    ImmutableGenerationBoundHandles,
    /// Consumers release handles and subscriptions on shutdown or disconnect.
    ReleaseConsumerResources,
    /// Every provider imposes explicit count, size, time and memory limits.
    ExplicitResourceQuotas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourcePolicy {
    ownership: OwnershipRule,
    rules: [ResourceRule; 5],
}

impl ResourcePolicy {
    pub(crate) const fn aureaos() -> Self {
        Self {
            ownership: OwnershipRule::new("resources", DomainOwner::SystemPolicy, false),
            rules: [
                ResourceRule::SystemServiceOwnsDiscovery,
                ResourceRule::StableOpaqueIdentifiers,
                ResourceRule::ImmutableGenerationBoundHandles,
                ResourceRule::ReleaseConsumerResources,
                ResourceRule::ExplicitResourceQuotas,
            ],
        }
    }

    pub const fn ownership(&self) -> OwnershipRule { self.ownership }
    pub const fn rules(&self) -> &[ResourceRule; 5] { &self.rules }
}
