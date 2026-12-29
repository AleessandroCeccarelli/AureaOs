// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-device bridge from snapshot-bound mode choices to KMS route allocation.

use std::{collections::HashMap, error::Error, fmt};

use aurea_desktop_api::display::ActiveRefreshStrategy;
use aurea_display::{
    DisplayBoundNativeMode, DisplayDeviceDiscoverySnapshot, DisplayDeviceKmsAllocation,
};
use aurea_drm::{DrmConnectorId, DrmDeviceIdentity};
use aurea_kms::{KmsRouteAllocationError, allocate_connector_routes};

/// One connector's already-selected native mode and explicit clone policy.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DisplayConnectorModeChoice {
    pub(crate) mode: DisplayBoundNativeMode,
    pub(crate) refresh_strategy: ActiveRefreshStrategy,
    pub(crate) clone_group: Option<u64>,
}

/// Why a device's route allocation could not be assembled safely.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayDeviceAllocationError {
    DuplicateModeChoice(DrmConnectorId),
    MissingModeChoice(DrmConnectorId),
    ChoiceForUnknownConnector(DrmConnectorId),
    ChoiceForDisconnectedConnector(DrmConnectorId),
    WrongDevice {
        expected: DrmDeviceIdentity,
        actual: DrmDeviceIdentity,
    },
    WrongDiscoveryRevision(DrmConnectorId),
    WrongConnector(DrmConnectorId),
    NativeModeMismatch(DrmConnectorId),
    Kms(KmsRouteAllocationError),
}

impl fmt::Display for DisplayDeviceAllocationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateModeChoice(connector) => write!(
                f,
                "connector {} has duplicate mode choices",
                connector.raw()
            ),
            Self::MissingModeChoice(connector) => write!(
                f,
                "connected connector {} has no selected mode",
                connector.raw()
            ),
            Self::ChoiceForUnknownConnector(connector) => write!(
                f,
                "mode choice references unknown connector {}",
                connector.raw()
            ),
            Self::ChoiceForDisconnectedConnector(connector) => write!(
                f,
                "mode choice references disconnected connector {}",
                connector.raw()
            ),
            Self::WrongDevice { expected, actual } => write!(
                f,
                "mode choice device mismatch: expected {expected}, got {actual}"
            ),
            Self::WrongDiscoveryRevision(connector) => write!(
                f,
                "mode choice for connector {} belongs to another discovery revision",
                connector.raw()
            ),
            Self::WrongConnector(connector) => write!(
                f,
                "mode catalog connector does not match connector {}",
                connector.raw()
            ),
            Self::NativeModeMismatch(connector) => write!(
                f,
                "selected native timing does not match connector {} snapshot entry",
                connector.raw()
            ),
            Self::Kms(error) => write!(f, "KMS route allocation failed: {error:?}"),
        }
    }
}

impl Error for DisplayDeviceAllocationError {}

/// Allocates all connected connector routes for one completed device snapshot.
///
/// Mode choices must already have been selected by the desktop display policy
/// and resolved through that snapshot's native mode catalog. This function
/// validates their provenance, then delegates encoder/CRTC allocation to KMS.
/// Connectors whose routing scan is unavailable remain without an assignment;
/// the topology planner will preserve them as unresolved instead of guessing.
pub(crate) fn allocate_device_routes(
    snapshot: &DisplayDeviceDiscoverySnapshot,
    choices: &[DisplayConnectorModeChoice],
) -> Result<DisplayDeviceKmsAllocation, DisplayDeviceAllocationError> {
    let mut by_connector = HashMap::with_capacity(choices.len());
    for choice in choices {
        let catalog = choice.mode.catalog();
        if catalog.device() != snapshot.device {
            return Err(DisplayDeviceAllocationError::WrongDevice {
                expected: snapshot.device,
                actual: catalog.device(),
            });
        }
        let connector = catalog.connector();
        if catalog.discovery_revision() != snapshot.discovery_revision() {
            return Err(DisplayDeviceAllocationError::WrongDiscoveryRevision(
                connector,
            ));
        }
        if by_connector.insert(connector, *choice).is_some() {
            return Err(DisplayDeviceAllocationError::DuplicateModeChoice(connector));
        }
    }

    let mut candidates = Vec::new();
    for connector in &snapshot.connectors {
        if connector.status != aurea_drm::DrmConnectorStatus::Connected {
            if by_connector.contains_key(&connector.connector) {
                return Err(
                    DisplayDeviceAllocationError::ChoiceForDisconnectedConnector(
                        connector.connector,
                    ),
                );
            }
            continue;
        }

        let choice = by_connector.remove(&connector.connector).ok_or(
            DisplayDeviceAllocationError::MissingModeChoice(connector.connector),
        )?;
        if choice.mode.catalog().connector() != connector.connector {
            return Err(DisplayDeviceAllocationError::WrongConnector(
                connector.connector,
            ));
        }

        let resources = snapshot
            .resources
            .connectors()
            .iter()
            .find(|item| item.connector() == connector.connector)
            .ok_or(DisplayDeviceAllocationError::ChoiceForUnknownConnector(
                connector.connector,
            ))?;
        let native_mode = resources
            .modes()
            .get(choice.mode.snapshot_index())
            .copied()
            .ok_or(DisplayDeviceAllocationError::NativeModeMismatch(
                connector.connector,
            ))?;

        if native_mode.native_timing() != Some(choice.mode.native_timing())
            || native_mode.width() != choice.mode.logical_mode().width()
            || native_mode.height() != choice.mode.logical_mode().height()
            || native_mode.refresh_millihz() != choice.mode.logical_mode().refresh_millihz()
        {
            return Err(DisplayDeviceAllocationError::NativeModeMismatch(
                connector.connector,
            ));
        }

        if let Some(candidate) = connector.route_candidate(native_mode, choice.clone_group) {
            candidates.push(candidate);
        }
    }

    if let Some(connector) = by_connector.keys().next().copied() {
        return Err(DisplayDeviceAllocationError::ChoiceForUnknownConnector(
            connector,
        ));
    }

    let assignments = allocate_connector_routes(snapshot.resources.crtcs(), &candidates)
        .map_err(DisplayDeviceAllocationError::Kms)?;

    Ok(DisplayDeviceKmsAllocation {
        device: snapshot.device,
        discovery_revision: snapshot.discovery_revision(),
        assignments,
    })
}
