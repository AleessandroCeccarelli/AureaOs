// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;
use aurea_drm_linux::DrmCardInventory;

use super::super::manager::DisplayGpuPolicyManager;
use super::super::topology::DisplayTransportTopologyObservation;
use super::super::transport_evidence::DisplayGpuThunderboltEvidence;
use super::manager::{
    DisplayGpuTransportLifecycleChange, DisplayGpuTransportLifecycleError,
    DisplayGpuTransportLifecycleManager,
};
use super::policy::{
    DisplayGpuTransportPolicyDecision, DisplayGpuTransportPolicyManager,
};
use super::state::DisplayGpuTransportLifecycleState;

/// One coordinated GPU transport observation, bound to a single inventory
/// and the transport snapshot supplied by the caller.
pub(crate) struct DisplayGpuLifecycleObservation {
    evidence: Vec<DisplayGpuThunderboltEvidence>,
    changes: Vec<DisplayGpuTransportLifecycleChange>,
    decisions: Vec<DisplayGpuTransportPolicyDecision>,
}

impl DisplayGpuLifecycleObservation {
    pub(crate) fn evidence(&self) -> &[DisplayGpuThunderboltEvidence] {
        &self.evidence
    }

    pub(crate) fn changes(&self) -> &[DisplayGpuTransportLifecycleChange] {
        &self.changes
    }

    pub(crate) fn decisions(&self) -> &[DisplayGpuTransportPolicyDecision] {
        &self.decisions
    }
}

/// Coordinates evidence collection, temporal validation and conservative
/// policy interpretation. It never opens devices or changes active owners.
pub(crate) struct DisplayGpuLifecycleCoordinator;

impl DisplayGpuLifecycleCoordinator {
    /// The caller must supply one validated seat inventory and the transport
    /// observation captured for the same composition cycle. No sysfs rescan
    /// is performed here. Lifecycle state is changed only after the complete
    /// evidence batch passes atomic temporal validation.
    pub(crate) fn observe(
        lifecycle: &mut DisplayGpuTransportLifecycleState,
        inventory: &DrmCardInventory,
        transport: &DisplayTransportTopologyObservation,
        active_owners: &[DrmDeviceIdentity],
    ) -> Result<DisplayGpuLifecycleObservation, DisplayGpuTransportLifecycleError> {
        let evidence = DisplayGpuPolicyManager::observe_transport(inventory, transport);
        let changes = DisplayGpuTransportLifecycleManager::observe(lifecycle, &evidence)?;
        let decisions = DisplayGpuTransportPolicyManager::resolve(&evidence, active_owners);

        Ok(DisplayGpuLifecycleObservation {
            evidence,
            changes,
            decisions,
        })
    }
}
