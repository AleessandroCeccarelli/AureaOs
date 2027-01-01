// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Deterministic client-side lifecycle coordination for versioned providers.

use super::{
    ProviderGeneration, ProviderId, ProviderInvalidation, ProviderLifecycleError,
    ProviderSnapshot, ProviderState,
};
use crate::system_policy::ContractVersion;

/// Tracks one provider's version and snapshot freshness without owning transport.
#[derive(Debug, Clone)]
pub struct ProviderLifecycleManager {
    provider_id: ProviderId,
    required_version: ContractVersion,
    state: ProviderState,
    snapshot_generation: Option<ProviderGeneration>,
    announced_generation: Option<ProviderGeneration>,
}

impl ProviderLifecycleManager {
    pub fn new(provider_id: ProviderId, required_version: ContractVersion) -> Self {
        Self {
            provider_id,
            required_version,
            state: ProviderState::Uninitialized,
            snapshot_generation: None,
            announced_generation: None,
        }
    }

    pub fn provider_id(&self) -> &ProviderId { &self.provider_id }
    pub const fn state(&self) -> ProviderState { self.state }
    pub const fn snapshot_generation(&self) -> Option<ProviderGeneration> {
        self.snapshot_generation
    }

    /// Accepts only a snapshot from the expected provider and a compatible
    /// contract version. A snapshot older than an observed invalidation is stale.
    pub fn accept_snapshot<T>(
        &mut self,
        snapshot: &ProviderSnapshot<T>,
    ) -> Result<(), ProviderLifecycleError> {
        if snapshot.provider_id() != &self.provider_id {
            return Err(ProviderLifecycleError::WrongProvider);
        }
        let version = snapshot.contract_version();
        if !version.is_major_compatible_with(self.required_version)
            || version < self.required_version
        {
            self.state = ProviderState::Incompatible;
            return Err(ProviderLifecycleError::IncompatibleVersion);
        }
        if self.snapshot_generation.is_some_and(|current| snapshot.generation() < current) {
            self.state = ProviderState::Stale;
            return Err(ProviderLifecycleError::StaleGeneration);
        }
        if self.announced_generation.is_some_and(|announced| snapshot.generation() < announced) {
            self.state = ProviderState::Stale;
            return Err(ProviderLifecycleError::SnapshotDoesNotCoverInvalidation);
        }

        self.snapshot_generation = Some(snapshot.generation());
        self.announced_generation = Some(snapshot.generation());
        self.state = ProviderState::Ready;
        Ok(())
    }

    /// Records a coalescible invalidation. The consumer must fetch a complete
    /// snapshot before treating provider state as current again.
    pub fn accept_invalidation(
        &mut self,
        invalidation: &ProviderInvalidation,
    ) -> Result<(), ProviderLifecycleError> {
        if invalidation.provider_id() != &self.provider_id {
            return Err(ProviderLifecycleError::WrongProvider);
        }
        let version = invalidation.contract_version();
        if !version.is_major_compatible_with(self.required_version)
            || version < self.required_version
        {
            self.state = ProviderState::Incompatible;
            return Err(ProviderLifecycleError::IncompatibleVersion);
        }
        let known = self.announced_generation.or(self.snapshot_generation);
        if known.is_some_and(|current| invalidation.generation() <= current) {
            return Err(ProviderLifecycleError::StaleGeneration);
        }
        self.announced_generation = Some(invalidation.generation());
        self.state = ProviderState::Stale;
        Ok(())
    }

    /// A transport reconnect never restores readiness by itself. A fresh
    /// snapshot is required to resynchronize state.
    pub fn mark_reconnected(&mut self) {
        self.state = if self.snapshot_generation.is_some() {
            ProviderState::Stale
        } else {
            ProviderState::Uninitialized
        };
    }

    pub fn mark_disconnected(&mut self) {
        self.state = ProviderState::Disconnected;
    }

    pub fn mark_unavailable(&mut self) {
        self.state = ProviderState::Unavailable;
    }

    pub fn mark_denied(&mut self) {
        self.state = ProviderState::Denied;
    }

    /// Requires a fresh snapshot after availability or authorization changes.
    pub fn require_resynchronization(&mut self) {
        self.state = if self.snapshot_generation.is_some() {
            ProviderState::Stale
        } else {
            ProviderState::Uninitialized
        };
    }

    pub const fn requires_snapshot(&self) -> bool {
        !matches!(self.state, ProviderState::Ready)
    }

    pub fn ensure_ready(&self) -> Result<(), ProviderLifecycleError> {
        if self.state == ProviderState::Ready {
            Ok(())
        } else {
            Err(ProviderLifecycleError::SnapshotRequired)
        }
    }
}
