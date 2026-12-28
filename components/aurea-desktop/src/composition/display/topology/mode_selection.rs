// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Applies the existing desktop mode policy to one exact DRM discovery snapshot.

use std::{collections::HashMap, error::Error, fmt};

use aurea_desktop_api::display::{
    DisplayDescriptor, DisplayManagementMode, DisplayMode, DisplayModeSelectionError,
    DisplayPolicyContext, DisplayRefreshPolicy, select_display_mode,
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
    pub(crate) descriptor: DisplayDescriptor,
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
    DescriptorDisconnected(DrmConnectorId),
    DescriptorModesMismatch(DrmConnectorId),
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
            Self::DescriptorDisconnected(id) => write!(
                f,
                "display descriptor for connector {} is disconnected",
                id.raw()
            ),
            Self::DescriptorModesMismatch(id) => write!(
                f,
                "display descriptor modes do not match connector {} native catalog",
                id.raw()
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
/// The caller supplies verified descriptors and explicit settings/context;
/// this adapter neither invents capabilities nor reads hidden user settings.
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
        if !policy.descriptor.connected {
            return Err(DisplayDeviceModeSelectionError::DescriptorDisconnected(
                connector.connector,
            ));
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

        if policy.descriptor.supported_modes != catalog.supported_modes() {
            return Err(DisplayDeviceModeSelectionError::DescriptorModesMismatch(
                connector.connector,
            ));
        }

        let selected = select_display_mode(
            &policy.descriptor,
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
