// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Device Lighting
// Copyright (C) 2026 Alessandro Ceccarelli

//! Platform-provider boundary. Providers are registered by the AURORA runtime.

use crate::{
    DeviceLightingId, LightingCommand, LightingDeviceProfile, LightingError, LightingSnapshot,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderDevice {
    pub profile: LightingDeviceProfile,
}

/// Hardware access boundary for a verified lighting implementation.
///
/// A provider must validate every command against the device's observed
/// capabilities. It must not infer support from product names or USB IDs.
pub trait LightingProvider: Send + Sync {
    fn provider_id(&self) -> &'static str;

    fn discover(&self) -> Result<Vec<ProviderDevice>, LightingError>;

    fn apply(
        &self,
        device: DeviceLightingId,
        command: LightingCommand,
    ) -> Result<LightingSnapshot, LightingError>;

    fn snapshot(&self, device: DeviceLightingId) -> Result<LightingSnapshot, LightingError>;
}
