// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Immutable ownership and consumption rules for display resources.

use super::{DomainOwner, OwnershipRule};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayRule {
    /// Display discovery and physical identity are owned by Display Service.
    SystemOwnedDiscoveryAndIdentity,
    /// Consumers use stable opaque display identifiers.
    StableDisplayIdentifiers,
    /// Modes and capabilities are published as coherent generation-bound snapshots.
    GenerationBoundCapabilitySnapshots,
    /// HDR, VRR, color and mode support must be based on observed capabilities.
    ObservedCapabilitiesOnly,
    /// Display configuration is requested through the owning system provider.
    ProviderOwnedConfiguration,
    /// Consumers cannot access host display nodes or maintain shadow inventories.
    NoPrivateDisplayDiscovery,
    /// Topology changes invalidate stale configuration and resource handles.
    InvalidateStaleDisplayReferences,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayPolicy {
    ownership: OwnershipRule,
    rules: [DisplayRule; 7],
}

impl DisplayPolicy {
    pub(crate) const fn aureaos() -> Self {
        Self {
            ownership: OwnershipRule::new("display", DomainOwner::DisplayService, false),
            rules: [
                DisplayRule::SystemOwnedDiscoveryAndIdentity,
                DisplayRule::StableDisplayIdentifiers,
                DisplayRule::GenerationBoundCapabilitySnapshots,
                DisplayRule::ObservedCapabilitiesOnly,
                DisplayRule::ProviderOwnedConfiguration,
                DisplayRule::NoPrivateDisplayDiscovery,
                DisplayRule::InvalidateStaleDisplayReferences,
            ],
        }
    }

    pub const fn ownership(&self) -> OwnershipRule { self.ownership }
    pub const fn rules(&self) -> &[DisplayRule; 7] { &self.rules }
}
