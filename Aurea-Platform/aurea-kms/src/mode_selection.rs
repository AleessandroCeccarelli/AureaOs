// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Final validation of snapshot-bound native mode selections.

use std::os::fd::AsFd;

use aurea_drm::{DrmDeviceIdentity, DrmNativeModeSelection, DrmResourceSnapshot};
use drm::control::Mode;
use drm_sys::drm_mode_modeinfo;

use crate::{KmsGenerationAuthority, KmsModeBlob, LinuxDrmDevice};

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

/// Reconstructs the exact drm-rs mode value from the owned native timing.
fn reconstruct_native_mode(selection: DrmNativeModeSelection) -> Mode {
    let timing = selection.timing();
    let raw = drm_mode_modeinfo {
        clock: timing.clock_khz(),
        hdisplay: timing.horizontal_active(),
        hsync_start: timing.horizontal_sync_start(),
        hsync_end: timing.horizontal_sync_end(),
        htotal: timing.horizontal_total(),
        hskew: timing.horizontal_skew(),
        vdisplay: timing.vertical_active(),
        vsync_start: timing.vertical_sync_start(),
        vsync_end: timing.vertical_sync_end(),
        vtotal: timing.vertical_total(),
        vscan: timing.vertical_scan(),
        vrefresh: timing.reported_refresh_hz(),
        flags: timing.flags(),
        type_: timing.mode_type(),
        // DRM mode names are descriptive metadata, not timing identity.
        // The complete timing and flag fields above are retained exactly.
        name: [0; 32],
    };
    Mode::from(raw)
}

/// Creates a kernel mode blob only after revalidating the selection against
/// the current device generation and exact connector discovery snapshot.
pub fn create_validated_native_mode_blob<D: AsFd>(
    device: &LinuxDrmDevice<D>,
    selection: DrmNativeModeSelection,
    generations: &KmsGenerationAuthority,
    current_discovery_revision: u64,
    snapshot: &DrmResourceSnapshot,
) -> Result<KmsModeBlob, KmsNativeModeBlobCreateError> {
    validate_native_mode_selection(
        selection,
        device.identity(),
        generations,
        current_discovery_revision,
        snapshot,
    )
    .map_err(KmsNativeModeBlobCreateError::Validation)?;

    let mode = reconstruct_native_mode(selection);
    KmsModeBlob::create_for_native_selection(device, selection, &mode)
        .map_err(KmsNativeModeBlobCreateError::Blob)
}

/// Failure to validate a selection or create its owned kernel blob.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KmsNativeModeBlobCreateError {
    Validation(KmsNativeModeSelectionError),
    Blob(String),
}

impl std::fmt::Display for KmsNativeModeBlobCreateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Validation(error) => write!(f, "native mode selection rejected: {error:?}"),
            Self::Blob(message) => write!(f, "native mode blob creation failed: {message}"),
        }
    }
}
impl std::error::Error for KmsNativeModeBlobCreateError {}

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
    let active = generations
        .active_device_generation()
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
    let connector = snapshot
        .connectors()
        .iter()
        .find(|entry| entry.connector() == catalog.connector())
        .filter(|entry| entry.status() == aurea_drm::DrmConnectorStatus::Connected)
        .ok_or(KmsNativeModeSelectionError::ConnectorUnavailable)?;
    let mode = connector
        .modes()
        .get(selection.snapshot_index())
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
