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

/// Framebuffer ownership evidence tied to the exact discovery revision that
/// supplied its physical scanout state.
pub(crate) struct DisplayStageScanoutFramebufferObservation {
    discovery_revision: u64,
    observation: aurea_display::DisplayScanoutFramebufferObservation,
}

impl DisplayStageScanoutFramebufferObservation {
    pub(crate) fn new(
        discovery_revision: u64,
        observation: aurea_display::DisplayScanoutFramebufferObservation,
    ) -> Self {
        Self {
            discovery_revision,
            observation,
        }
    }

    pub(crate) const fn discovery_revision(&self) -> u64 {
        self.discovery_revision
    }

    pub(crate) fn observation(&self) -> &aurea_display::DisplayScanoutFramebufferObservation {
        &self.observation
    }
}
