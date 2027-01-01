// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Applies the existing desktop mode policy to one exact DRM discovery snapshot.

use std::{collections::HashMap, error::Error, fmt};

use aurea_desktop_api::display::{
    DisplayCapabilities, DisplayManagementMode, DisplayMode, DisplayModeSelectionError,
    DisplayPolicyContext, DisplayRefreshPolicy, select_display_mode_from_capabilities,
};
use aurea_display::{
    DisplayBoundNativeMode, DisplayDeviceDiscoverySnapshot, DisplayModeCatalogError,
    DisplayModeCatalogIdentity, DisplayNativeModeCatalog,
};
use aurea_drm::{DrmConnectorId, DrmConnectorStatus};

use super::allocation::DisplayConnectorModeChoice;

/// Explicit user/system policy inputs for one connected DRM connector.
#[derive(Debug, Clone)]
pub(crate) struct DisplayConnectorModePolicy {
    pub(crate) connector: DrmConnectorId,
    /// Exact active owner generation that produced the policy evidence.
    pub(crate) device_generation: u64,
    /// Exact discovery revision that produced the connector and native modes.
    pub(crate) discovery_revision: u64,
    /// Effective capabilities verified by the active provider; unknown values remain None.
    pub(crate) capabilities: DisplayCapabilities,
    pub(crate) management: DisplayManagementMode,
    pub(crate) requested_mode: Option<DisplayMode>,
    pub(crate) refresh: DisplayRefreshPolicy,
    pub(crate) context: DisplayPolicyContext,
    pub(crate) clone_group: Option<u64>,
}

/// Failure to select and bind a mode without guessing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayDeviceModeSelectionError {
    DuplicatePolicy(DrmConnectorId),
    MissingPolicy(DrmConnectorId),
    PolicyForUnknownConnector(DrmConnectorId),
    PolicyForDisconnectedConnector(DrmConnectorId),
    DeviceGenerationMismatch {
        connector: DrmConnectorId,
        expected: u64,
        actual: u64,
    },
    DiscoveryRevisionMismatch {
        connector: DrmConnectorId,
        expected: u64,
        actual: u64,
    },
    InvalidCatalogIdentity(DrmConnectorId),
    Selection {
        connector: DrmConnectorId,
        error: DisplayModeSelectionError,
    },
    Catalog {
        connector: DrmConnectorId,
        error: DisplayModeCatalogError,
    },
}

impl fmt::Display for DisplayDeviceModeSelectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicatePolicy(id) => {
                write!(f, "connector {} has duplicate display policies", id.raw())
            }
            Self::MissingPolicy(id) => write!(
                f,
                "connected connector {} has no display policy input",
                id.raw()
            ),
            Self::PolicyForUnknownConnector(id) => write!(
                f,
                "display policy references unknown connector {}",
                id.raw()
            ),
            Self::PolicyForDisconnectedConnector(id) => write!(
                f,
                "display policy references disconnected connector {}",
                id.raw()
            ),
            Self::DeviceGenerationMismatch {
                connector,
                expected,
                actual,
            } => write!(
                f,
                "connector {} policy belongs to device generation {actual}, expected {expected}",
                connector.raw()
            ),
            Self::DiscoveryRevisionMismatch {
                connector,
                expected,
                actual,
            } => write!(
                f,
                "connector {} policy belongs to discovery revision {actual}, expected {expected}",
                connector.raw()
            ),
            Self::InvalidCatalogIdentity(id) => write!(
                f,
                "unable to create native catalog identity for connector {}",
                id.raw()
            ),
            Self::Selection { connector, error } => write!(
                f,
                "display mode policy failed for connector {}: {error:?}",
                connector.raw()
            ),
            Self::Catalog { connector, error } => write!(
                f,
                "native mode binding failed for connector {}: {error:?}",
                connector.raw()
            ),
        }
    }
}

impl Error for DisplayDeviceModeSelectionError {}

/// Selects logical modes using the existing desktop policy, then binds each
/// result to the exact native timing from this discovery snapshot.
///
/// The caller supplies explicit settings/context and effective capabilities;
/// supported modes are taken only from this exact native discovery snapshot.
/// No provisional DisplayId or public descriptor is required.
pub(crate) fn select_device_mode_choices(
    snapshot: &DisplayDeviceDiscoverySnapshot,
    device_generation: u64,
    policies: &[DisplayConnectorModePolicy],
) -> Result<Vec<DisplayConnectorModeChoice>, DisplayDeviceModeSelectionError> {
    let mut by_connector = HashMap::with_capacity(policies.len());
    for policy in policies {
        if by_connector.insert(policy.connector, policy).is_some() {
            return Err(DisplayDeviceModeSelectionError::DuplicatePolicy(
                policy.connector,
            ));
        }
    }

    let mut choices = Vec::new();
    for connector in &snapshot.connectors {
        if connector.status != DrmConnectorStatus::Connected {
            if by_connector.contains_key(&connector.connector) {
                return Err(
                    DisplayDeviceModeSelectionError::PolicyForDisconnectedConnector(
                        connector.connector,
                    ),
                );
            }
            continue;
        }

        let policy = by_connector.remove(&connector.connector).ok_or(
            DisplayDeviceModeSelectionError::MissingPolicy(connector.connector),
        )?;
        if policy.device_generation != device_generation {
            return Err(DisplayDeviceModeSelectionError::DeviceGenerationMismatch {
                connector: connector.connector,
                expected: device_generation,
                actual: policy.device_generation,
            });
        }
        if policy.discovery_revision != snapshot.discovery_revision() {
            return Err(DisplayDeviceModeSelectionError::DiscoveryRevisionMismatch {
                connector: connector.connector,
                expected: snapshot.discovery_revision(),
                actual: policy.discovery_revision,
            });
        }

        let resources = snapshot
            .resources
            .connectors()
            .iter()
            .find(|item| item.connector() == connector.connector)
            .ok_or(DisplayDeviceModeSelectionError::PolicyForUnknownConnector(
                connector.connector,
            ))?;

        let identity = DisplayModeCatalogIdentity::new(
            snapshot.device,
            device_generation,
            connector.connector,
            snapshot.discovery_revision(),
        )
        .ok_or(DisplayDeviceModeSelectionError::InvalidCatalogIdentity(
            connector.connector,
        ))?;

        let catalog =
            DisplayNativeModeCatalog::new(identity, resources.modes()).map_err(|error| {
                DisplayDeviceModeSelectionError::Catalog {
                    connector: connector.connector,
                    error,
                }
            })?;

        let selected = select_display_mode_from_capabilities(
            catalog.supported_modes(),
            &policy.capabilities,
            policy.management,
            policy.requested_mode,
            policy.refresh,
            policy.context,
        )
        .map_err(|error| DisplayDeviceModeSelectionError::Selection {
            connector: connector.connector,
            error,
        })?;

        let mode: DisplayBoundNativeMode = catalog.resolve(selected.mode()).map_err(|error| {
            DisplayDeviceModeSelectionError::Catalog {
                connector: connector.connector,
                error,
            }
        })?;

        choices.push(DisplayConnectorModeChoice {
            mode,
            refresh_strategy: selected.refresh_strategy(),
            clone_group: policy.clone_group,
        });
    }

    if let Some(connector) = by_connector.keys().next().copied() {
        return Err(DisplayDeviceModeSelectionError::PolicyForUnknownConnector(
            connector,
        ));
    }

    Ok(choices)
}
