// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Global Display topology registry and immutable planning boundary.

use aurea_display::{
    DisplayOutputRegistry, DisplayRouteTransitionError, DisplayRouteTransitionPlan,
    DisplayTopologyInput,
};
use aurea_drm::DrmDeviceIdentity;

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
