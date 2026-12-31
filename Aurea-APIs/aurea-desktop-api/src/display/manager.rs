// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Transactional display configuration service contract.

use std::sync::mpsc::Receiver;

use super::{
    capabilities::{DisplayDescriptor, DisplayId},
    events::DisplayEvent,
    layout::DisplayLayout,
    limits::MAX_ACTIVE_DISPLAYS,
    modes::DisplayMode,
    policy::{DisplayManagementMode, DisplayRefreshPolicy},
    identity::DisplayIdentityEvidence,
};

/// Configuration requested for one display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayOutputConfiguration {
    pub display: DisplayId,
    /// None lets Automatic management select a supported mode.
    pub mode: Option<DisplayMode>,
    pub refresh_policy: DisplayRefreshPolicy,
}

/// Complete configuration submitted as one atomic operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayConfiguration {
    pub management_mode: DisplayManagementMode,
    pub layout: DisplayLayout,
    pub outputs: Vec<DisplayOutputConfiguration>,
}

/// One descriptor paired with the physical identity evidence observed
/// in the same complete inventory pass. The evidence is part of the freshness
/// boundary; matching descriptors alone is insufficient for persistent policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayInventoryExpectation {
    pub descriptor: DisplayDescriptor,
    pub identity: DisplayIdentityEvidence,
}

/// Current display inventory and effective configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayManagerSnapshot {
    pub displays: Vec<DisplayDescriptor>,
    pub configuration: DisplayConfiguration,
}

/// Failures returned by the display service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayManagerError {
    TooManyActiveDisplays { maximum: usize },
    DuplicateDisplay,
    UnknownDisplay,
    InvalidPrimaryDisplay,
    InvalidMode,
    UnsupportedRefreshPolicy,
    ConfigurationRejected,
    StaleInventory,
    ApplyFailed,
    RollbackFailed,
}

impl DisplayConfiguration {
    /// Validates invariants independent from hardware/backend capabilities.
    pub fn validate(&self) -> Result<(), DisplayManagerError> {
        let mut ids = std::collections::BTreeSet::new();
        for output in &self.outputs {
            if !ids.insert(output.display) {
                return Err(DisplayManagerError::DuplicateDisplay);
            }
        }

        let active = self
            .layout
            .placements
            .iter()
            .filter(|placement| placement.enabled)
            .count();
        if active > MAX_ACTIVE_DISPLAYS {
            return Err(DisplayManagerError::TooManyActiveDisplays {
                maximum: MAX_ACTIVE_DISPLAYS,
            });
        }

        match (active, self.layout.primary_display) {
            (0, None) => {}
            (0, Some(_)) => return Err(DisplayManagerError::InvalidPrimaryDisplay),
            (_, None) => return Err(DisplayManagerError::InvalidPrimaryDisplay),
            (_, Some(primary)) => {
                let is_enabled = self
                    .layout
                    .placements
                    .iter()
                    .any(|placement| placement.display == primary && placement.enabled);
                if !is_enabled {
                    return Err(DisplayManagerError::InvalidPrimaryDisplay);
                }
            }
        }

        for output in &self.outputs {
            let enabled = self
                .layout
                .placements
                .iter()
                .any(|placement| placement.display == output.display && placement.enabled);
            if enabled
                && ((self.management_mode == DisplayManagementMode::Manual
                    && output.mode.is_none())
                    || (output.refresh_policy == DisplayRefreshPolicy::Fixed
                        && output.mode.is_none()))
            {
                return Err(DisplayManagerError::InvalidMode);
            }
        }

        let mut placement_ids = std::collections::BTreeSet::new();
        for placement in &self.layout.placements {
            if !placement_ids.insert(placement.display) {
                return Err(DisplayManagerError::DuplicateDisplay);
            }
            if !self
                .outputs
                .iter()
                .any(|output| output.display == placement.display)
            {
                return Err(DisplayManagerError::UnknownDisplay);
            }
        }

        if placement_ids != ids {
            return Err(DisplayManagerError::ConfigurationRejected);
        }

        Ok(())
    }
}

/// Trusted service that owns display inventory and configuration.
///
/// Implementations must validate the complete request before changing state.
/// Applying a configuration is transactional: on failure, restore the last
/// known working configuration and report rollback failure separately.
/// The service must never claim VRR availability unless the active driver and
/// complete presentation pipeline have verified it.
pub trait DisplayManager: Send + Sync {
    fn snapshot(&self) -> DisplayManagerSnapshot;
    fn apply_configuration(
        &self,
        configuration: DisplayConfiguration,
    ) -> Result<(), DisplayManagerError>;

    /// Atomically verifies the complete expected display inventory and applies
    /// the configuration while holding the service's topology/configuration
    /// serialization boundary. Implementations must not implement this as a
    /// separate snapshot() followed by apply_configuration() call: that would
    /// permit a hotplug race between validation and commit.
    ///
    /// Each expected entry binds connection state, supported modes, verified
    /// capabilities and physical identity evidence from the same observation.
    /// A mismatch in either descriptor or identity evidence must return StaleInventory without
    /// changing the active configuration.
    fn apply_configuration_if_inventory_matches(
        &self,
        expected_displays: &[DisplayInventoryExpectation],
        configuration: DisplayConfiguration,
    ) -> Result<(), DisplayManagerError>;

    fn subscribe(&self) -> Receiver<DisplayEvent>;
}

#[cfg(test)]
#[path = "../../tests/unit/display/manager_tests.rs"]
mod tests;
