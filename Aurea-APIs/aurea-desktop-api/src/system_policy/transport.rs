// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Immutable rules for cross-process and in-process service transport.

use super::{DomainOwner, OwnershipRule};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportRule {
    /// A transport is an implementation detail; typed API contracts are canonical.
    ContractBeforeTransport,
    /// Cross-process endpoints authenticate identity from trusted transport metadata.
    AuthenticatePeerFromTransport,
    /// Protected operations are authorized at the receiving service boundary.
    AuthorizeEveryProtectedOperation,
    /// D-Bus is one supported transport, not the public API's semantic definition.
    DbusIsAdapterOnly,
    /// Large immutable resources travel through bounded read-only descriptors.
    DescriptorForLargeImmutableResources,
    /// Version mismatch and unknown required fields fail closed.
    RejectIncompatibleContracts,
    /// Subscribers get an initial coherent snapshot before subsequent changes.
    InitialSnapshotBeforeUpdates,
    /// Disconnect, owner loss and session end release subscriptions and resources.
    ReleaseOnDisconnect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportPolicy {
    ownership: OwnershipRule,
    rules: [TransportRule; 8],
}

impl TransportPolicy {
    pub(crate) const fn aureaos() -> Self {
        Self {
            ownership: OwnershipRule::new("transport", DomainOwner::TransportService, false),
            rules: [
                TransportRule::ContractBeforeTransport,
                TransportRule::AuthenticatePeerFromTransport,
                TransportRule::AuthorizeEveryProtectedOperation,
                TransportRule::DbUsIsAdapterOnly,
                TransportRule::DescriptorForLargeImmutableResources,
                TransportRule::RejectIncompatibleContracts,
                TransportRule::InitialSnapshotBeforeUpdates,
                TransportRule::ReleaseOnDisconnect,
            ],
        }
    }

    pub const fn ownership(&self) -> OwnershipRule { self.ownership }
    pub const fn rules(&self) -> &[TransportRule; 8] { &self.rules }
}
