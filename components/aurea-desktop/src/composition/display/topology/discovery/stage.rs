// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Provenance-preserving result of one device discovery pass.

use aurea_display::DisplayDeviceDiscoverySnapshot;

use super::super::capabilities::DisplayConnectorCapabilitySnapshot;

/// Discovery facts bound to the exact active device generation and revision.
/// The stage owns no DRM descriptor and performs no mode selection or KMS
/// allocation; it can safely cross the policy-resolution boundary as data.
pub(crate) struct DisplayDeviceDiscoveryStage {
    pub(crate) snapshot: DisplayDeviceDiscoverySnapshot,
    pub(crate) generation: u64,
    pub(crate) capabilities: Vec<DisplayConnectorCapabilitySnapshot>,
}

impl DisplayDeviceDiscoveryStage {
    pub(crate) fn new(
        snapshot: DisplayDeviceDiscoverySnapshot,
        generation: u64,
        capabilities: Vec<DisplayConnectorCapabilitySnapshot>,
    ) -> Self {
        Self {
            snapshot,
            generation,
            capabilities,
        }
    }
}
