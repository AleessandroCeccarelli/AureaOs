// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates the pure projection of one captured discovery snapshot.

use aurea_display::DisplayDeviceDiscoverySnapshot;

use super::batch::{DisplayDiscoveryBatchError, DisplayTopologyDiscoveryBatch};
use super::super::super::DisplayDeviceOwner;

use super::stage::DisplayDeviceDiscoveryStage;
use super::super::capabilities::{
    DisplayCapabilityProjectionError, project_connector_capabilities,
};

/// Stateless coordinator: it never opens devices or performs discovery itself.
pub(crate) struct DisplayDiscoveryCoordinator;

impl DisplayDiscoveryCoordinator {
    pub(crate) fn project(
        snapshot: DisplayDeviceDiscoverySnapshot,
        generation: u64,
    ) -> Result<DisplayDeviceDiscoveryStage, DisplayCapabilityProjectionError> {
        let capabilities = project_connector_capabilities(&snapshot)?;
        Ok(DisplayDeviceDiscoveryStage::new(
            snapshot,
            generation,
            capabilities,
        ))
    }
    /// Captures one stage from every active device before any mode selection
    /// or KMS allocation is attempted. The returned batch is deterministic and
    /// rejects duplicate owners; no preferences or effective capabilities are
    /// inferred at this boundary.
    pub(crate) fn collect_complete_batch(
        owners: &[&DisplayDeviceOwner],
    ) -> Result<DisplayTopologyDiscoveryBatch, DisplayDiscoveryBatchError> {
        let mut stages = Vec::with_capacity(owners.len());
        for owner in owners {
            let identity = owner.identity();
            let stage = owner
                .discover_topology_stage()
                .map_err(|source| DisplayDiscoveryBatchError::Device {
                    identity,
                    source,
                })?;
            stages.push((identity, stage));
        }
        DisplayTopologyDiscoveryBatch::new(stages)
    }

}
