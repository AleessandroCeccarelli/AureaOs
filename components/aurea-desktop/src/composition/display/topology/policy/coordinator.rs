// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resolves one coherent preferences snapshot across a complete discovery batch.

use std::{error::Error, fmt};

use aurea_desktop_api::display::{DisplayCapabilities, DisplayPolicyContext};
use aurea_display::DisplayPreferencesSnapshot;
use aurea_drm::{DrmConnectorId, DrmDeviceIdentity};

use super::manager::{DisplayPolicyProvider, DisplayPolicyProviderError};
use super::outcome::DisplayConnectorPolicyDecision;
use crate::composition::display::topology::capabilities::DisplayConnectorCapabilitySnapshot;
use crate::composition::display::topology::discovery::DisplayTopologyDiscoveryBatch;

/// Effective pipeline evidence and workload context for one exact discovered
/// connector. Both generation fields must be copied from the exact discovery
/// stage that produced the connector. Callers must provide one entry per
/// connector, including explicit None values when a provider cannot establish a fact.
#[derive(Debug, Clone)]
pub(crate) struct DisplayConnectorPolicyEvidence {
    pub(crate) device: DrmDeviceIdentity,
    pub(crate) connector: DrmConnectorId,
    pub(crate) device_generation: u64,
    pub(crate) discovery_revision: u64,
    pub(crate) effective_capabilities: Option<DisplayCapabilities>,
    pub(crate) context: Option<DisplayPolicyContext>,
}

/// One policy decision bound to the exact physical connector, active device
/// generation and discovery revision.
#[derive(Debug, Clone)]
pub(crate) struct DisplayTopologyPolicyDecision {
    pub(crate) device: DrmDeviceIdentity,
    pub(crate) device_generation: u64,
    pub(crate) discovery_revision: u64,
    pub(crate) decision: DisplayConnectorPolicyDecision,
}

/// Complete worker-wide policy projection. Decisions preserve deterministic
/// discovery-batch order and carry the exact device generation and discovery
/// revision used to resolve persistent preferences and live capability evidence.
/// They remain separate from mode selection/KMS allocation.
pub(crate) struct DisplayTopologyPolicyBatch {
    pub(crate) active_devices: Vec<DrmDeviceIdentity>,
    pub(crate) decisions: Vec<DisplayTopologyPolicyDecision>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayTopologyPolicyError {
    DuplicateEvidence {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    MissingEvidence {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    DeviceGenerationMismatch {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
        expected: u64,
        actual: u64,
    },
    DiscoveryRevisionMismatch {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
        expected: u64,
        actual: u64,
    },
    UnexpectedEvidence {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    Provider(DisplayPolicyProviderError),
}

impl fmt::Display for DisplayTopologyPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateEvidence { device, connector } => write!(
                f,
                "duplicate policy evidence for device {device}, connector {}",
                connector.raw()
            ),
            Self::MissingEvidence { device, connector } => write!(
                f,
                "policy evidence is missing for device {device}, connector {}",
                connector.raw()
            ),
            Self::DeviceGenerationMismatch {
                device,
                connector,
                expected,
                actual,
            } => write!(
                f,
                "policy evidence for device {device}, connector {} belongs to device generation {actual}, expected {expected}",
                connector.raw()
            ),
            Self::DiscoveryRevisionMismatch {
                device,
                connector,
                expected,
                actual,
            } => write!(
                f,
                "policy evidence for device {device}, connector {} belongs to discovery revision {actual}, expected {expected}",
                connector.raw()
            ),
            Self::UnexpectedEvidence { device, connector } => write!(
                f,
                "policy evidence references undiscovered device {device}, connector {}",
                connector.raw()
            ),
            Self::Provider(error) => {
                write!(f, "Display policy provider rejected its input: {error:?}")
            }
        }
    }
}

impl Error for DisplayTopologyPolicyError {}

/// Composition boundary for global policy resolution. This manager owns no
/// storage, hardware descriptors, or capability discovery responsibilities.
pub(crate) struct DisplayTopologyPolicyCoordinator;

impl DisplayTopologyPolicyCoordinator {
    pub(crate) fn resolve(
        discovery: &DisplayTopologyDiscoveryBatch,
        saved: &DisplayPreferencesSnapshot,
        evidence: &[DisplayConnectorPolicyEvidence],
    ) -> Result<DisplayTopologyPolicyBatch, DisplayTopologyPolicyError> {
        let mut connectors = Vec::<DisplayConnectorCapabilitySnapshot>::new();
        let mut connector_generations = Vec::new();
        let mut effective_capabilities = Vec::new();
        let mut contexts = Vec::new();
        let mut decisions = Vec::new();
        let mut consumed = vec![false; evidence.len()];

        for (device, stage) in &discovery.stages {
            for connector in &stage.capabilities {
                let matches = evidence
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| {
                        item.device == *device && item.connector == connector.connector
                    })
                    .collect::<Vec<_>>();
                if matches.len() > 1 {
                    return Err(DisplayTopologyPolicyError::DuplicateEvidence {
                        device: *device,
                        connector: connector.connector,
                    });
                }
                let Some((index, item)) = matches.first().copied() else {
                    return Err(DisplayTopologyPolicyError::MissingEvidence {
                        device: *device,
                        connector: connector.connector,
                    });
                };
                if item.device_generation != stage.generation {
                    return Err(DisplayTopologyPolicyError::DeviceGenerationMismatch {
                        device: *device,
                        connector: connector.connector,
                        expected: stage.generation,
                        actual: item.device_generation,
                    });
                }
                if item.discovery_revision != connector.discovery_revision {
                    return Err(DisplayTopologyPolicyError::DiscoveryRevisionMismatch {
                        device: *device,
                        connector: connector.connector,
                        expected: connector.discovery_revision,
                        actual: item.discovery_revision,
                    });
                }
                consumed[index] = true;
                connectors.push(connector.clone());
                connector_generations.push(stage.generation);
                effective_capabilities.push(item.effective_capabilities.clone());
                contexts.push(item.context);
            }
        }

        if let Some((index, item)) = evidence
            .iter()
            .enumerate()
            .find(|(index, _)| !consumed[*index])
        {
            let _ = index;
            return Err(DisplayTopologyPolicyError::UnexpectedEvidence {
                device: item.device,
                connector: item.connector,
            });
        }

        let resolved =
            DisplayPolicyProvider::resolve(saved, &connectors, &effective_capabilities, &contexts)
                .map_err(DisplayTopologyPolicyError::Provider)?;

        for ((connector, device_generation), decision) in
            connectors.iter().zip(connector_generations).zip(resolved)
        {
            decisions.push(DisplayTopologyPolicyDecision {
                device: connector.device,
                device_generation,
                discovery_revision: connector.discovery_revision,
                decision,
            });
        }

        Ok(DisplayTopologyPolicyBatch {
            active_devices: discovery.active_devices.clone(),
            decisions,
        })
    }
}
