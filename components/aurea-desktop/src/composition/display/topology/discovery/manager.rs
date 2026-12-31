// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates the pure projection of one captured discovery snapshot.

use aurea_display::DisplayDeviceDiscoverySnapshot;

use super::stage::DisplayDeviceDiscoveryStage;
use crate::composition::display::topology::{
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
}
