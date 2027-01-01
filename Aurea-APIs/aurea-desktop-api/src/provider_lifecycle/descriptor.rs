// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Stable provider and feature discovery metadata.

use std::collections::BTreeSet;

use crate::system_policy::ContractVersion;

/// Maximum number of advertised capabilities in one provider descriptor.\npub const MAX_PROVIDER_CAPABILITIES: usize = 256;\n\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum ProviderDescriptorError {\n    TooManyCapabilities,\n    DuplicateCapability,\n}\n

use super::ProviderId;

/// Stable identifier for one optional capability exposed by a provider.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProviderCapabilityId(String);

impl ProviderCapabilityId {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= 128
            && value.split('.').all(|segment| {
                !segment.is_empty()
                    && segment.bytes().all(|byte| {
                        byte.is_ascii_lowercase()
                            || byte.is_ascii_digit()
                            || byte == b'-'
                            || byte == b'_'
                    })
            });
        valid.then_some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Public, non-sensitive description of one provider contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderDescriptor {
    provider_id: ProviderId,
    contract_version: ContractVersion,
    capabilities: Vec<ProviderCapabilityId>,
}

impl ProviderDescriptor {
    pub fn new(
        provider_id: ProviderId,
        contract_version: ContractVersion,
        capabilities: Vec<ProviderCapabilityId>,
    ) -> Result<Self, ProviderDescriptorError> {
        if capabilities.len() > MAX_PROVIDER_CAPABILITIES {
            return Err(ProviderDescriptorError::TooManyCapabilities);
        }
        let mut unique = BTreeSet::new();
        if capabilities.iter().any(|capability| !unique.insert(capability)) {
            return Err(ProviderDescriptorError::DuplicateCapability);
        }
        Ok(Self { provider_id, contract_version, capabilities })
    }

    pub fn provider_id(&self) -> &ProviderId { &self.provider_id }
    pub const fn contract_version(&self) -> ContractVersion { self.contract_version }
    pub fn capabilities(&self) -> &[ProviderCapabilityId] { &self.capabilities }

    pub fn supports(&self, capability: &ProviderCapabilityId) -> bool {
        self.capabilities.iter().any(|supported| supported == capability)
    }
}
