// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;
use aurea_kms::{ThunderboltAuthorizationState, ThunderboltSysfsNodeRole, TransportSysfsDomain};

use super::super::topology::DisplayTransportTopologyObservation;
use super::evidence::DisplayGpuHardwareEvidence;

/// Result of correlating a PCI GPU path with the observed Thunderbolt tree.
/// This is transport evidence, not an external-GPU role or graphics-readiness claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayGpuThunderboltState {
    NoPciPath,
    TransportUnavailable,
    NoConnectedDeviceAncestor,
    AmbiguousConnectedDeviceAncestor,
    AuthorizationUnavailable,
    Unauthorized,
    InvalidAuthorization,
    Authorized,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DisplayGpuThunderboltEvidence {
    identity: DrmDeviceIdentity,
    state: DisplayGpuThunderboltState,
    transport_revision: Option<u64>,
    thunderbolt_entry_index: Option<usize>,
}

impl DisplayGpuThunderboltEvidence {
    pub(crate) const fn identity(&self) -> DrmDeviceIdentity {
        self.identity
    }
    pub(crate) const fn state(&self) -> DisplayGpuThunderboltState {
        self.state
    }
    pub(crate) const fn transport_revision(&self) -> Option<u64> {
        self.transport_revision
    }
    pub(crate) const fn thunderbolt_entry_index(&self) -> Option<usize> {
        self.thunderbolt_entry_index
    }
}

pub(crate) struct DisplayGpuThunderboltEvidenceManager;

impl DisplayGpuThunderboltEvidenceManager {
    /// Joins PCI sysfs ancestry to one uniquely observed Thunderbolt connected
    /// device and preserves the kernel authorization state without guessing.
    pub(crate) fn correlate(
        devices: &[DisplayGpuHardwareEvidence],
        transport: &DisplayTransportTopologyObservation,
    ) -> Vec<DisplayGpuThunderboltEvidence> {
        devices
            .iter()
            .map(|device| Self::correlate_one(device, transport))
            .collect()
    }

    fn correlate_one(
        device: &DisplayGpuHardwareEvidence,
        transport: &DisplayTransportTopologyObservation,
    ) -> DisplayGpuThunderboltEvidence {
        let base = |state, revision, entry_index| DisplayGpuThunderboltEvidence {
            identity: device.identity(),
            state,
            transport_revision: revision,
            thunderbolt_entry_index: entry_index,
        };
        let Some(pci_path) = device.pci_sysfs_path() else {
            return base(DisplayGpuThunderboltState::NoPciPath, None, None);
        };
        let Some(graph) = transport.hierarchy_graph.as_ref() else {
            return base(DisplayGpuThunderboltState::TransportUnavailable, None, None);
        };
        let Ok(thunderbolt) = &transport.thunderbolt else {
            return base(
                DisplayGpuThunderboltState::TransportUnavailable,
                Some(graph.observation_revision),
                None,
            );
        };

        let matches = graph
            .thunderbolt_classifications
            .iter()
            .filter(|classification| {
                classification.node.domain == TransportSysfsDomain::Thunderbolt
                    && classification.node.relative_path.is_none()
                    && classification.role == ThunderboltSysfsNodeRole::ConnectedDevice
                    && thunderbolt
                        .entries
                        .get(classification.node.entry_index)
                        .and_then(|entry| entry.canonical_path.as_ref().ok())
                        .is_some_and(|path| pci_path.starts_with(path))
            })
            .collect::<Vec<_>>();

        let [classification] = matches.as_slice() else {
            let state = if matches.is_empty() {
                DisplayGpuThunderboltState::NoConnectedDeviceAncestor
            } else {
                DisplayGpuThunderboltState::AmbiguousConnectedDeviceAncestor
            };
            return base(state, Some(graph.observation_revision), None);
        };

        let entry_index = classification.node.entry_index;
        let authorization = graph
            .thunderbolt_authorization
            .iter()
            .filter(|item| item.node == classification.node)
            .collect::<Vec<_>>();
        let [authorization] = authorization.as_slice() else {
            return base(
                DisplayGpuThunderboltState::AuthorizationUnavailable,
                Some(graph.observation_revision),
                Some(entry_index),
            );
        };
        let state = match authorization.state {
            ThunderboltAuthorizationState::Authorized => DisplayGpuThunderboltState::Authorized,
            ThunderboltAuthorizationState::Unauthorized => DisplayGpuThunderboltState::Unauthorized,
            ThunderboltAuthorizationState::Unknown => {
                DisplayGpuThunderboltState::AuthorizationUnavailable
            }
            ThunderboltAuthorizationState::InvalidValue => {
                DisplayGpuThunderboltState::InvalidAuthorization
            }
        };
        base(state, Some(graph.observation_revision), Some(entry_index))
    }
}
