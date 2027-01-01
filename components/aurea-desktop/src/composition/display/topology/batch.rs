// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Complete worker-wide Display observation batches and collection errors.

use std::{error::Error, fmt};

use aurea_display::{DisplayTopologyError, DisplayTopologyInput};
use aurea_drm::DrmDeviceIdentity;
use aurea_drm_linux::DrmCardInventory;
use aurea_kms::{
    TransportTopologyDeltaAvailability, TransportTopologyGraphDelta, TransportTopologyTrackerError,
    TransportTopologyUpdate,
};

use super::super::gpu_policy::{
    DisplayGpuLifecycleCoordinator, DisplayGpuLifecycleObservation, DisplayGpuPolicyManager,
    DisplayGpuThunderboltEvidence, DisplayGpuTransportLifecycleError,
    DisplayGpuTransportLifecycleState,
};
use super::allocation::DisplayConnectorModeChoice;
use super::capabilities::DisplayConnectorCapabilitySnapshot;
use super::transport::{
    DisplayDrmTypecConnectorJoin, DisplayDrmUsb4PortJoin, DisplayTransportTopologyObservation,
};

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
                write!(
                    f,
                    "active Display device {device} was listed more than once"
                )
            }
            Self::MissingActiveSnapshot(device) => {
                write!(
                    f,
                    "complete topology batch is missing discovery for active device {device}"
                )
            }
            Self::SnapshotForInactiveDevice(device) => {
                write!(
                    f,
                    "topology batch contains discovery for inactive device {device}"
                )
            }
            Self::Input(error) => write!(f, "invalid Display topology input: {error:?}"),
        }
    }
}

impl Error for DisplayTopologyBatchError {}

/// Failure while collecting a complete observation from the active owners.
#[derive(Debug)]
pub(crate) enum DisplayTopologyCollectionError {
    DuplicateActiveDevice(DrmDeviceIdentity),
    DeviceDiscovery {
        device: DrmDeviceIdentity,
        source: DisplayTopologyObservationError,
    },
    Batch(DisplayTopologyBatchError),
    TransportObservationRevisionExhausted,
    TransportTracker(TransportTopologyTrackerError),
}

impl fmt::Display for DisplayTopologyCollectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateActiveDevice(device) => {
                write!(f, "Display owner {device} was supplied more than once")
            }
            Self::DeviceDiscovery { device, source } => {
                write!(
                    f,
                    "unable to collect topology from Display owner {device}: {source}"
                )
            }
            Self::Batch(error) => write!(f, "incomplete Display topology batch: {error}"),
            Self::TransportObservationRevisionExhausted => {
                f.write_str("Display transport observation revision space is exhausted")
            }
            Self::TransportTracker(error) => {
                write!(
                    f,
                    "unable to advance Display transport topology tracker: {error}"
                )
            }
        }
    }
}

impl Error for DisplayTopologyCollectionError {}

/// Failure to bind GPU lifecycle evaluation to the exact active-owner set
/// captured by this complete topology batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayTopologyGpuLifecycleError {
    ActiveDeviceMissingFromInventory(DrmDeviceIdentity),
    Lifecycle(DisplayGpuTransportLifecycleError),
}

impl fmt::Display for DisplayTopologyGpuLifecycleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ActiveDeviceMissingFromInventory(identity) => write!(
                f,
                "active Display device {identity} is absent from the supplied seat inventory"
            ),
            Self::Lifecycle(error) => {
                write!(f, "GPU transport lifecycle rejected the batch: {error:?}")
            }
        }
    }
}

impl Error for DisplayTopologyGpuLifecycleError {}

/// Complete worker-wide input together with per-connector hardware facts and
/// one global Type-C/Thunderbolt transport observation.
pub(crate) struct DisplayTopologyObservationBatch {
    pub(crate) input: DisplayTopologyInput,
    pub(crate) active_devices: Vec<DrmDeviceIdentity>,
    pub(crate) capabilities: Vec<DisplayConnectorCapabilitySnapshot>,
    pub(crate) mode_choices: Vec<DisplayConnectorModeChoice>,
    pub(crate) drm_typec_connector_joins: Vec<DisplayDrmTypecConnectorJoin>,
    pub(crate) drm_usb4_port_joins: Vec<DisplayDrmUsb4PortJoin>,
    pub(crate) transports: DisplayTransportTopologyObservation,
}

impl DisplayTopologyObservationBatch {
    /// Returns the transport delta only when this batch is a comparison
    /// against a previously accepted observation. A baseline is not a
    /// hotplug event and an unavailable transport scan is not an empty graph.
    pub(crate) fn transport_delta(&self) -> Option<&TransportTopologyGraphDelta> {
        match self.transports.lifecycle_update.as_ref() {
            Some(TransportTopologyUpdate::Compared(delta)) => Some(delta),
            Some(TransportTopologyUpdate::Baseline { .. }) | None => None,
        }
    }

    /// Correlates the supplied complete seat inventory with this batch's exact
    /// worker-wide transport capture. It performs no sysfs rescan and does not
    /// infer GPU roles or authorize device admission.
    pub(crate) fn gpu_transport_evidence(
        &self,
        inventory: &DrmCardInventory,
    ) -> Vec<DisplayGpuThunderboltEvidence> {
        DisplayGpuPolicyManager::observe_transport(inventory, &self.transports)
    }

    /// Advances GPU transport lifecycle and policy from this batch's exact
    /// global transport capture and exact active-owner set. Every active owner
    /// must still exist in the supplied seat inventory; no owner set can be
    /// substituted by the caller and no additional sysfs scan is performed.
    pub(crate) fn observe_gpu_lifecycle(
        &self,
        lifecycle: &mut DisplayGpuTransportLifecycleState,
        inventory: &DrmCardInventory,
    ) -> Result<DisplayGpuLifecycleObservation, DisplayTopologyGpuLifecycleError> {
        for identity in &self.active_devices {
            if inventory.candidate(*identity).is_none() {
                return Err(
                    DisplayTopologyGpuLifecycleError::ActiveDeviceMissingFromInventory(*identity),
                );
            }
        }

        DisplayGpuLifecycleCoordinator::observe(
            lifecycle,
            inventory,
            &self.transports,
            &self.active_devices,
        )
        .map_err(DisplayTopologyGpuLifecycleError::Lifecycle)
    }

    /// Reports whether this batch contains a comparable Thunderbolt node
    /// inventory. Relation comparability is intentionally a separate signal.
    pub(crate) fn thunderbolt_nodes_comparable(&self) -> bool {
        self.transport_delta().is_some_and(|delta| {
            delta.thunderbolt.availability
                == aurea_kms::TransportTopologyDeltaAvailability::Comparable
        })
    }

    /// Reports whether Thunderbolt hierarchy relations can be reconciled
    /// without ambiguity or scan diagnostics.
    pub(crate) fn thunderbolt_relations_comparable(&self) -> bool {
        self.transport_delta().is_some_and(|delta| {
            delta.thunderbolt.availability
                == aurea_kms::TransportTopologyDeltaAvailability::Comparable
                && delta.thunderbolt.relations_comparable
        })
    }
}
