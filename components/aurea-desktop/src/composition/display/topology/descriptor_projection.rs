// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Builds public Display descriptors only from committed output identities.

use std::{collections::HashSet, error::Error, fmt};

use aurea_desktop_api::display::{DisplayDescriptor, DisplayId};
use aurea_display::{DisplayOutputId, DisplayOutputRegistry};

use super::capabilities::DisplayConnectorCapabilitySnapshot;

/// Connector evidence that is not yet eligible for a public runtime identity.
///
/// This is intentionally retained as discovery data rather than converted to
/// a provisional DisplayDescriptor. The output publication transaction is the
/// only authority allowed to allocate and expose a DisplayId.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnpublishedDisplayConnector {
    pub(crate) device: aurea_drm::DrmDeviceIdentity,
    pub(crate) connector: aurea_drm::DrmConnectorId,
    pub(crate) discovery_revision: u64,
    pub(crate) status: aurea_drm::DrmConnectorStatus,
    pub(crate) identity_evidence: Option<aurea_desktop_api::display::DisplayIdentityEvidence>,
}

/// A descriptor inventory separated into published and not-yet-published data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DisplayDescriptorProjection {
    pub(crate) displays: Vec<(
        DisplayDescriptor,
        aurea_desktop_api::display::DisplayIdentityEvidence,
    )>,
    pub(crate) unpublished: Vec<UnpublishedDisplayConnector>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayDescriptorProjectionError {
    InvalidPublishedOutputId(DisplayId),
    MissingPublishedOutput(DisplayId),
    PublishedGenerationMismatch {
        display: DisplayId,
        expected: u64,
        actual: u64,
    },
    DuplicateDisplayId(DisplayId),
    DuplicateConnector {
        device: aurea_drm::DrmDeviceIdentity,
        connector: aurea_drm::DrmConnectorId,
    },
}

impl fmt::Display for DisplayDescriptorProjectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPublishedOutputId(id) => {
                write!(formatter, "published DisplayId {} is invalid", id.0)
            }
            Self::MissingPublishedOutput(id) => {
                write!(
                    formatter,
                    "published output {} is absent from the registry",
                    id.0
                )
            }
            Self::PublishedGenerationMismatch {
                display,
                expected,
                actual,
            } => write!(
                formatter,
                "published output {} generation changed from {expected} to {actual}",
                display.0
            ),
            Self::DuplicateDisplayId(id) => {
                write!(formatter, "duplicate published DisplayId {}", id.0)
            }
            Self::DuplicateConnector { device, connector } => write!(
                formatter,
                "duplicate discovery entry for device {device} connector {}",
                connector.raw()
            ),
        }
    }
}

impl Error for DisplayDescriptorProjectionError {}

/// Projects one complete capability batch against the exact committed output
/// registry. Unpublished connectors are returned separately and never receive
/// synthetic IDs or user-facing descriptors.
pub(crate) fn project_display_descriptors(
    capabilities: &[DisplayConnectorCapabilitySnapshot],
    registry: &DisplayOutputRegistry,
) -> Result<DisplayDescriptorProjection, DisplayDescriptorProjectionError> {
    let mut displays = Vec::new();
    let mut unpublished = Vec::new();
    let mut ids = HashSet::with_capacity(capabilities.len());
    let mut connectors = HashSet::with_capacity(capabilities.len());

    for capability in capabilities {
        if !connectors.insert((capability.device, capability.connector)) {
            return Err(DisplayDescriptorProjectionError::DuplicateConnector {
                device: capability.device,
                connector: capability.connector,
            });
        }

        let Some((display_id, expected_generation)) = capability.published_output else {
            unpublished.push(UnpublishedDisplayConnector {
                device: capability.device,
                connector: capability.connector,
                discovery_revision: capability.discovery_revision,
                status: capability.status,
                identity_evidence: capability.identity_evidence.clone(),
            });
            continue;
        };

        if !ids.insert(display_id) {
            return Err(DisplayDescriptorProjectionError::DuplicateDisplayId(
                display_id,
            ));
        }

        let output_id = DisplayOutputId::from_raw(display_id.0).ok_or(
            DisplayDescriptorProjectionError::InvalidPublishedOutputId(display_id),
        )?;
        let output = registry.get(output_id).ok_or(
            DisplayDescriptorProjectionError::MissingPublishedOutput(display_id),
        )?;

        if output.device() != capability.device || output.connector() != capability.connector {
            return Err(DisplayDescriptorProjectionError::MissingPublishedOutput(
                display_id,
            ));
        }
        if output.generation() != expected_generation {
            return Err(
                DisplayDescriptorProjectionError::PublishedGenerationMismatch {
                    display: display_id,
                    expected: expected_generation,
                    actual: output.generation(),
                },
            );
        }

        let identity = output.identity_evidence().clone();
        let name = capability
            .connector_name
            .clone()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "Display output".to_owned());

        displays.push((
            DisplayDescriptor {
                id: display_id,
                name,
                connector: capability.connector_type,
                connected: capability.status == aurea_drm::DrmConnectorStatus::Connected,
                supported_modes: capability.supported_modes.clone(),
                current_mode: capability.current_mode,
                capabilities: capability.sink_capabilities.clone(),
            },
            identity,
        ));
    }

    displays.sort_by_key(|(descriptor, _)| descriptor.id);
    unpublished.sort_by_key(|connector| (connector.device, connector.connector));

    Ok(DisplayDescriptorProjection {
        displays,
        unpublished,
    })
}
