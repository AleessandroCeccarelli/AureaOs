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
use crate::composition::display::topology::discovery::DisplayTopologyDiscoveryBatch;
use crate::composition::display::topology::capabilities::DisplayConnectorCapabilitySnapshot;

/// Effective pipeline evidence and workload context for one exact discovered
/// connector. Callers must provide one entry per connector, including explicit
/// None values when a provider cannot establish a fact.
#[derive(Debug, Clone)]
pub(crate) struct DisplayConnectorPolicyEvidence {
    pub(crate) device: DrmDeviceIdentity,
    pub(crate) connector: DrmConnectorId,
    pub(crate) discovery_revision: u64,
    pub(crate) effective_capabilities: Option<DisplayCapabilities>,
    pub(crate) context: Option<DisplayPolicyContext>,
}

/// One policy decision bound to the exact physical connector and discovery revision.
#[derive(Debug, Clone)]
pub(crate) struct DisplayTopologyPolicyDecision {
    pub(crate) device: DrmDeviceIdentity,
    pub(crate) discovery_revision: u64,
    pub(crate) decision: DisplayConnectorPolicyDecision,
}

/// Complete worker-wide policy projection. Decisions preserve deterministic
/// discovery-batch order and remain separate from mode selection/KMS allocation.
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
            Self::UnexpectedEvidence { device, connector } => write!(
                f,
                "policy evidence references undiscovered device {device}, connector {}",
                connector.raw()
            ),
            Self::Provider(error) => write!(f, "Display policy provider rejected its input: {error:?}"),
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
                        item.device == *device
                            && item.connector == connector.connector
                            && item.discovery_revision == connector.discovery_revision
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
                consumed[index] = true;
                connectors.push(connector.clone());
                effective_capabilities.push(item.effective_capabilities.clone());
                contexts.push(item.context);
            }
        }

        if let Some((index, item)) = evidence.iter().enumerate().find(|(index, _)| !consumed[*index]) {
            let _ = index;
            return Err(DisplayTopologyPolicyError::UnexpectedEvidence {
                device: item.device,
                connector: item.connector,
            });
        }

        let resolved = DisplayPolicyProvider::resolve(
            saved,
            &connectors,
            &effective_capabilities,
            &contexts,
        )
        .map_err(DisplayTopologyPolicyError::Provider)?;

        for (connector, decision) in connectors.iter().zip(resolved) {
            decisions.push(DisplayTopologyPolicyDecision {
                device: connector.device,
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
