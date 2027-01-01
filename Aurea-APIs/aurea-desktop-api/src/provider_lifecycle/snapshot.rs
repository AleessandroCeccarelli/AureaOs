// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Versioned snapshot and invalidation envelopes shared by providers.

use super::{ProviderContractVersion, ProviderGeneration, ProviderId};
/// Complete provider state captured at one immutable generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderSnapshot<T> {
    provider_id: ProviderId,
    contract_version: ProviderContractVersion,
    generation: ProviderGeneration,
    value: T,
}

impl<T> ProviderSnapshot<T> {
    pub fn new(
        provider_id: ProviderId,
        contract_version: ProviderContractVersion,
        generation: ProviderGeneration,
        value: T,
    ) -> Self {
        Self { provider_id, contract_version, generation, value }
    }

    pub fn provider_id(&self) -> &ProviderId { &self.provider_id }
    pub const fn contract_version(&self) -> ProviderContractVersion { self.contract_version }
    pub const fn generation(&self) -> ProviderGeneration { self.generation }
    pub fn value(&self) -> &T { &self.value }
    pub fn into_value(self) -> T { self.value }
}

/// Lightweight notification that authoritative provider state has advanced.
/// It is a refresh hint, not a replayable event log or an authorization token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderInvalidation {
    provider_id: ProviderId,
    contract_version: ProviderContractVersion,
    generation: ProviderGeneration,
}

impl ProviderInvalidation {
    pub fn new(
        provider_id: ProviderId,
        contract_version: ProviderContractVersion,
        generation: ProviderGeneration,
    ) -> Self {
        Self { provider_id, contract_version, generation }
    }

    pub fn provider_id(&self) -> &ProviderId { &self.provider_id }
    pub const fn contract_version(&self) -> ProviderContractVersion { self.contract_version }
    pub const fn generation(&self) -> ProviderGeneration { self.generation }
}
