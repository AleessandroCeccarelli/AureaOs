// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Immutable ownership and consumption rules for system input.

use super::{DomainOwner, OwnershipRule};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputRule {
    /// Device discovery, physical identity and hotplug state belong to Input Service.
    SystemOwnedDeviceDiscovery,
    /// Applications consume normalized semantic events and capabilities.
    ConsumeNormalizedInput,
    /// Seat focus and delivery authorization are resolved by trusted system components.
    SystemOwnedFocusAndRouting,
    /// Device-specific settings are applied by the owning input provider.
    ProviderOwnedDeviceSettings,
    /// Consumers cannot scan host device nodes or create parallel device inventories.
    NoPrivateDeviceDiscovery,
    /// Disconnect and generation changes invalidate stale device references.
    InvalidateStaleDeviceReferences,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputPolicy {
    ownership: OwnershipRule,
    rules: [InputRule; 6],
}

impl InputPolicy {
    pub(crate) const fn aureaos() -> Self {
        Self {
            ownership: OwnershipRule::new("input", DomainOwner::InputService, false),
            rules: [
                InputRule::SystemOwnedDeviceDiscovery,
                InputRule::ConsumeNormalizedInput,
                InputRule::SystemOwnedFocusAndRouting,
                InputRule::ProviderOwnedDeviceSettings,
                InputRule::NoPrivateDeviceDiscovery,
                InputRule::InvalidateStaleDeviceReferences,
            ],
        }
    }

    pub const fn ownership(&self) -> OwnershipRule { self.ownership }
    pub const fn rules(&self) -> &[InputRule; 6] { &self.rules }
}
