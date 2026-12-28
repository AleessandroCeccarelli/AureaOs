// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Global Display topology registry and immutable planning boundary.

use std::{collections::HashSet, error::Error, fmt};

use aurea_display::{
    DisplayDeviceDiscoverySnapshot, DisplayDeviceKmsAllocation, DisplayOutputRegistry,
    DisplayRouteTransitionError, DisplayRouteTransitionPlan, DisplayTopologyError,
    DisplayTopologyInput,
};
use aurea_drm::DrmDeviceIdentity;

/// Failure to assemble a complete worker-wide topology observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayTopologyBatchError {
    DuplicateActiveDevice(DrmDeviceIdentity),
    MissingActiveSnapshot(DrmDeviceIdentity),
    SnapshotForInactiveDevice(DrmDeviceIdentity),
    Input(DisplayTopologyError),
}

impl fmt::Display for DisplayTopologyBatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateActiveDevice(device) => {
                write!(f, "active Display device {device} was listed more than once")
            }
            Self::MissingActiveSnapshot(device) => {
                write!(f, "complete topology batch is missing discovery for active device {device}")
            }
            Self::SnapshotForInactiveDevice(device) => {
                write!(f, "topology batch contains discovery for inactive device {device}")
            }
            Self::Input(error) => write!(f, "invalid Display topology input: {error:?}"),
        }
    }
}

impl Error for DisplayTopologyBatchError {}

/// Composition-owned coordinator shared by every admitted Display device.
///
/// This owner contains only global logical topology state. DRM descriptors,
/// Session tokens, GBM/KMS managers, event sources and transition slots remain
/// in their respective per-device owners.
pub(crate) struct DisplayTopologyOwner {
    registry: DisplayOutputRegistry,
}

impl DisplayTopologyOwner {
    /// Creates the one registry for the compositor worker lifetime.
    pub(crate) fn new() -> Self {
        Self {
            registry: DisplayOutputRegistry::new(),
        }
    }

    /// Borrows the global registry for read-only identity resolution/planning.
    pub(crate) fn registry(&self) -> &DisplayOutputRegistry {
        &self.registry
    }

    /// Grants one exclusive mutation window to the composition transaction
    /// that publishes or retires outputs through their owning device runtime.
    pub(crate) fn registry_mut(&mut self) -> &mut DisplayOutputRegistry {
        &mut self.registry
    }

    /// Joins discovery and KMS allocation results only when every active
    /// device has one complete snapshot. The platform adapter additionally
    /// requires exactly one allocation result per snapshot, including an
    /// explicit empty result for a device with no assigned routes.
    pub(crate) fn assemble_complete_input(
        snapshots: &[DisplayDeviceDiscoverySnapshot],
        allocations: &[DisplayDeviceKmsAllocation],
        active_devices: &[DrmDeviceIdentity],
    ) -> Result<DisplayTopologyInput, DisplayTopologyBatchError> {
        let mut expected = HashSet::with_capacity(active_devices.len());
        for device in active_devices {
            if !expected.insert(*device) {
                return Err(DisplayTopologyBatchError::DuplicateActiveDevice(*device));
            }
        }

        let input = DisplayTopologyInput::from_discovery_allocations(snapshots, allocations)
            .map_err(DisplayTopologyBatchError::Input)?;

        let observed = input
            .observation
            .observed_devices
            .iter()
            .copied()
            .collect::<HashSet<_>>();

        if let Some(device) = expected.difference(&observed).next() {
            return Err(DisplayTopologyBatchError::MissingActiveSnapshot(*device));
        }
        if let Some(device) = observed.difference(&expected).next() {
            return Err(DisplayTopologyBatchError::SnapshotForInactiveDevice(*device));
        }

        Ok(input)
    }

    /// Prepares one immutable global diff from a complete, validated input.
    /// Callers must not invoke this with a partial active-device collection.
    pub(crate) fn prepare_plan(
        &self,
        input: &DisplayTopologyInput,
        active_devices: &[DrmDeviceIdentity],
    ) -> Result<DisplayRouteTransitionPlan, DisplayRouteTransitionError> {
        DisplayRouteTransitionPlan::prepare(&self.registry, input, active_devices)
    }

    /// Derives the only plan a per-device transition owner may receive.
    pub(crate) fn plan_for_device(
        &self,
        plan: &DisplayRouteTransitionPlan,
        device: DrmDeviceIdentity,
    ) -> Result<DisplayRouteTransitionPlan, DisplayRouteTransitionError> {
        plan.for_device(&self.registry, device)
    }
}
