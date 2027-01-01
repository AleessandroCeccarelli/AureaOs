// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Common typed provider lifecycle boundary.

use std::sync::mpsc::Receiver;

use super::{
    ProviderContractVersion, ProviderDescriptor, ProviderId, ProviderInvalidation,
    ProviderLifecycleError, ProviderSnapshot,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderAccessError {
    Unavailable,
    Denied,
    IncompatibleVersion,
    ResourceLimit,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderSubscriptionError {
    Unavailable,
    Denied,
    ResourceLimit,
    Closed,
}

/// Shared lifecycle boundary implemented by typed system providers.
///
/// Implementations must make snapshot-and-subscribe atomic with respect to
/// publication: the returned snapshot is coherent, and every later published
/// generation is represented by an invalidation. Invalidation receivers are
/// bounded; bursts may be coalesced, so consumers always reload a full snapshot.
/// Implementations must cap active subscriptions and return ResourceLimit
/// instead of allocating without bound.
pub trait VersionedProvider: Send + Sync {
    type Snapshot: Send + Sync;

    fn descriptor(&self) -> &ProviderDescriptor;

    fn provider_id(&self) -> &ProviderId { self.descriptor().provider_id() }

    fn contract_version(&self) -> crate::system_policy::ContractVersion {
        self.descriptor().contract_version()
    }

    fn snapshot(&self) -> Result<ProviderSnapshot<Self::Snapshot>, ProviderAccessError>;

    fn snapshot_and_subscribe(
        &self,
    ) -> Result<
        (ProviderSnapshot<Self::Snapshot>, Receiver<ProviderInvalidation>),
        ProviderSubscriptionError,
    >;

    /// Provider implementations may use this helper to ensure the lifecycle
    /// manager belongs to the same stable provider identity.
    fn validate_lifecycle_manager(
        &self,
        manager: &super::ProviderLifecycleManager,
    ) -> Result<(), ProviderLifecycleError> {
        if manager.provider_id() == self.provider_id() {
            Ok(())
        } else {
            Err(ProviderLifecycleError::WrongProvider)
        }
    }
}
