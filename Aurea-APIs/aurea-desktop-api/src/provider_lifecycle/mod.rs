// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Shared, transport-independent provider lifecycle contract.

mod descriptor;
mod identity;
mod manager;
mod provider;
mod snapshot;
mod state;

pub use descriptor::{
    MAX_PROVIDER_CAPABILITIES, ProviderCapabilityId, ProviderDescriptor,
    ProviderDescriptorError,
};
pub use identity::{ProviderContractVersion, ProviderGeneration, ProviderId};
pub use manager::ProviderLifecycleManager;
pub use provider::{ProviderAccessError, ProviderSubscriptionError, VersionedProvider};
pub use snapshot::{ProviderInvalidation, ProviderSnapshot};
pub use state::{ProviderLifecycleError, ProviderState};
