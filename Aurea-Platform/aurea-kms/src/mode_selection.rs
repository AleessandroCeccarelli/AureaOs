// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Final validation of snapshot-bound native mode selections.

use aurea_drm::{
    DrmDeviceIdentity, DrmNativeModeSelection, DrmResourceSnapshot,
};
use crate::{KmsGenerationAuthority};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsNativeModeSelectionError {
    DeviceMismatch,
    DeviceNotActive,
    DeviceGenerationMismatch { expected: u64, actual: u64 },
    DiscoveryRevisionMismatch { expected: u64, actual: u64 },
    ConnectorUnavailable,
    SnapshotIndexUnavailable,
    NativeTimingMismatch,
}

/// Revalidates a Display-issued selection against the current per-device
/// inventory before any native mode blob may be created.
///
/// The caller must supply the revision assigned to the exact current snapshot;
/// revisions are owned by the Display discovery coordinator, not inferred here.
pub fn validate_native_mode_selection(
    selection: DrmNativeModeSelection,
    device: DrmDeviceIdentity,
    generations: &KmsGenerationAuthority,
    current_discovery_revision: u64,
    snapshot: &DrmResourceSnapshot,
) -> Result<(), KmsNativeModeSelectionError> {
    let catalog = selection.catalog();
    if catalog.device() != device {
        return Err(KmsNativeModeSelectionError::DeviceMismatch);
    }
    let active = generations.active_device_generation()
        .ok_or(KmsNativeModeSelectionError::DeviceNotActive)?;
    if catalog.device_generation() != active {
        return Err(KmsNativeModeSelectionError::DeviceGenerationMismatch {
            expected: active,
            actual: catalog.device_generation(),
        });
    }
    if catalog.discovery_revision() != current_discovery_revision {
        return Err(KmsNativeModeSelectionError::DiscoveryRevisionMismatch {
            expected: current_discovery_revision,
            actual: catalog.discovery_revision(),
        });
    }
    let connector = snapshot.connectors().iter()
        .find(|entry| entry.connector() == catalog.connector())
        .filter(|entry| entry.status() == aurea_drm::DrmConnectorStatus::Connected)
        .ok_or(KmsNativeModeSelectionError::ConnectorUnavailable)?;
    let mode = connector.modes().get(selection.snapshot_index())
        .ok_or(KmsNativeModeSelectionError::SnapshotIndexUnavailable)?;
    if mode.native_timing() != Some(selection.timing())
        || mode.width() != selection.width()
        || mode.height() != selection.height()
        || mode.refresh_millihz() != selection.refresh_millihz()
    {
        return Err(KmsNativeModeSelectionError::NativeTimingMismatch);
    }
    Ok(())
}
