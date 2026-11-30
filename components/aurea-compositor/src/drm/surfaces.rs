// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns native Smithay DRM surfaces for discovered physical outputs.

use std::{collections::HashMap, error::Error, fmt};

use smithay::{
    backend::drm::DrmSurface,
    reexports::drm::control::{connector, crtc},
};

use crate::output::OutputId;

mod initialize;

/// Failures encountered while assigning CRTCs and creating DRM surfaces.
#[derive(Debug)]
pub enum DrmSurfaceManagerError {
    Discovery(String),
    MissingNativeConfiguration(OutputId),
    UnsupportedMode {
        output_id: OutputId,
    },
    ConnectorQuery {
        output_id: OutputId,
        message: String,
    },
    EncoderQuery {
        output_id: OutputId,
        encoder_id: u32,
        message: String,
    },
    NoCompatibleCrtc(OutputId),
    DuplicateCrtc(crtc::Handle),
    SurfaceCreation {
        output_id: OutputId,
        message: String,
    },
    SurfaceTransferBusy {
        output_id: OutputId,
        reason: &'static str,
    },
}

impl fmt::Display for DrmSurfaceManagerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Discovery(message) => write!(f, "DRM output discovery failed: {message}"),
            Self::MissingNativeConfiguration(id) => write!(
                f,
                "DRM output {id} has no native connector/mode configuration"
            ),
            Self::UnsupportedMode { output_id } => write!(
                f,
                "DRM output {output_id} does not support the requested logical mode"
            ),
            Self::ConnectorQuery { output_id, message } => write!(
                f,
                "Failed to query connector for output {output_id}: {message}"
            ),
            Self::EncoderQuery {
                output_id,
                encoder_id,
                message,
            } => write!(
                f,
                "Failed to query encoder {encoder_id} for output {output_id}: {message}"
            ),
            Self::NoCompatibleCrtc(id) => {
                write!(f, "No unused compatible CRTC is available for output {id}")
            }
            Self::DuplicateCrtc(crtc) => write!(f, "CRTC {crtc:?} was assigned more than once"),
            Self::SurfaceCreation { output_id, message } => write!(
                f,
                "Failed to create DRM surface for output {output_id}: {message}"
            ),
            Self::SurfaceTransferBusy { output_id, reason } => write!(
                f,
                "Cannot transfer DRM surface for output {output_id} to Smithay: {reason}"
            ),
        }
    }
}

impl Error for DrmSurfaceManagerError {}

/// A physical output and its native KMS surface before Smithay handoff.
pub struct ManagedDrmSurface {
    output_id: OutputId,
    connector: connector::Handle,
    native_modes: Vec<(
        crate::drm::output::DrmModeInfo,
        smithay::reexports::drm::control::Mode,
    )>,
    surface: DrmSurface,
}

impl ManagedDrmSurface {
    pub fn output_id(&self) -> OutputId {
        self.output_id
    }

    pub fn connector(&self) -> connector::Handle {
        self.connector
    }

    pub fn crtc(&self) -> crtc::Handle {
        self.surface.crtc()
    }

    /// Returns the retained native DRM timings for this connector.
    pub fn native_modes(
        &self,
    ) -> &[(
        crate::drm::output::DrmModeInfo,
        smithay::reexports::drm::control::Mode,
    )] {
        &self.native_modes
    }

    pub fn surface(&self) -> &DrmSurface {
        &self.surface
    }
}

/// Minimal KMS configuration needed to recreate a transferred surface.
///
/// Smithay's DrmSurface is not Clone. Keep this value across presenter
/// construction so a failed DrmCompositor initialization can restore the
/// original CRTC/connector/mode assignment.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DrmSurfaceRecovery {
    pub(crate) crtc: crtc::Handle,
    pub(crate) connector: connector::Handle,
    pub(crate) mode: smithay::reexports::drm::control::Mode,
}

/// Exclusive handoff of an idle native surface to Smithay's DrmCompositor.
pub(crate) struct DrmSurfaceTransfer {
    pub(crate) output_id: OutputId,
    pub(crate) connector: connector::Handle,
    pub(crate) native_modes: Vec<(
        crate::drm::output::DrmModeInfo,
        smithay::reexports::drm::control::Mode,
    )>,
    pub(crate) recovery: DrmSurfaceRecovery,
    pub(crate) surface: DrmSurface,
}

/// Owns all KMS surfaces created for one DRM device.
///
/// CRTC allocation is exclusive within this manager. A manager must be
/// discarded before its parent DRM device is removed or reset.
#[derive(Default)]
pub struct DrmSurfaceManager {
    surfaces: HashMap<OutputId, ManagedDrmSurface>,
    crtc_owners: HashMap<crtc::Handle, OutputId>,
}

/// Preserves already-created KMS surfaces when a later output fails initialization.
///
/// The caller must retain partial_manager until its surfaces have been
/// successfully disabled or the DRM device is confirmed removed.
pub struct DrmSurfaceInitFailure {
    pub partial_manager: DrmSurfaceManager,
    pub cause: DrmSurfaceManagerError,
}

impl DrmSurfaceInitFailure {
    pub fn into_parts(self) -> (DrmSurfaceManager, DrmSurfaceManagerError) {
        (self.partial_manager, self.cause)
    }
}

impl DrmSurfaceManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, output_id: OutputId) -> Option<&ManagedDrmSurface> {
        self.surfaces.get(&output_id)
    }

    pub fn get_mut(&mut self, output_id: OutputId) -> Option<&mut ManagedDrmSurface> {
        self.surfaces.get_mut(&output_id)
    }

    /// Transfers the native surface to Smithay while retaining enough
    /// connector/mode metadata to recreate it if presenter construction fails.
    pub(crate) fn take_for_smithay(
        &mut self,
        output_id: OutputId,
    ) -> Result<DrmSurfaceTransfer, DrmSurfaceManagerError> {
        let managed = self
            .surfaces
            .remove(&output_id)
            .ok_or(DrmSurfaceManagerError::UnsupportedMode { output_id })?;
        self.crtc_owners.remove(&managed.crtc());

        let ManagedDrmSurface {
            output_id,
            connector,
            native_modes,
            surface,
        } = managed;
        let recovery = DrmSurfaceRecovery {
            crtc: surface.crtc(),
            connector,
            mode: surface.current_mode(),
        };

        Ok(DrmSurfaceTransfer {
            output_id,
            connector,
            native_modes,
            recovery,
            surface,
        })
    }

    /// Recreates the DRM surface after Smithay consumed it but failed to
    /// construct its native compositor. Smithay does not return the consumed
    /// surface on error, so the retained CRTC/connector/mode tuple is the
    /// recovery source. The manager remains a surface-ownership registry only.
    pub(crate) fn restore_after_failed_smithay_handoff(
        &mut self,
        device: &mut crate::drm::device::DrmDevice,
        output_id: OutputId,
        connector: connector::Handle,
        native_modes: Vec<(
            crate::drm::output::DrmModeInfo,
            smithay::reexports::drm::control::Mode,
        )>,
        recovery: DrmSurfaceRecovery,
    ) -> Result<(), DrmSurfaceManagerError> {
        if self.surfaces.contains_key(&output_id) {
            return Err(DrmSurfaceManagerError::SurfaceTransferBusy {
                output_id,
                reason: "the output already has a managed KMS surface",
            });
        }
        if self.crtc_owners.contains_key(&recovery.crtc) {
            return Err(DrmSurfaceManagerError::DuplicateCrtc(recovery.crtc));
        }

        let surface = device.recreate_surface(recovery).map_err(|error| {
            DrmSurfaceManagerError::SurfaceCreation {
                output_id,
                message: error.to_string(),
            }
        })?;

        // Smithay's failed constructor never returned a presenter. The
        // recreated surface is therefore idle and ready for a later handoff.
        let managed = ManagedDrmSurface {
            output_id,
            connector,
            native_modes,
            surface,
        };

        self.crtc_owners.insert(recovery.crtc, output_id);
        self.surfaces.insert(output_id, managed);
        Ok(())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&OutputId, &ManagedDrmSurface)> {
        self.surfaces.iter()
    }

    pub fn crtc_owner(&self, crtc: crtc::Handle) -> Option<OutputId> {
        self.crtc_owners.get(&crtc).copied()
    }

    /// Releases userspace references after Udev confirms physical device removal.
    ///
    /// This must only be used from a confirmed `UdevEvent::Removed` path. The
    /// kernel has already detached the DRM device and torn down its KMS state,
    /// so issuing further disable ioctls is both unnecessary and likely to fail.
    /// Dependent GBM/GLES/DRM owners must still be released after this manager.
    pub fn release_after_device_removal(&mut self) {
        self.surfaces.clear();
        self.crtc_owners.clear();
    }

    /// Disables every untransferred KMS surface before releasing its ownership.
    ///
    /// Every surface is attempted. Successfully disabled surfaces are removed;
    /// failed surfaces and their CRTC ownership remain retained so callers can
    /// retry teardown before releasing dependent DRM/GBM/GLES resources.
    pub fn clear(&mut self) -> Result<(), String> {
        let output_ids: Vec<_> = self.surfaces.keys().copied().collect();
        let mut errors = Vec::new();
        let mut cleared = Vec::new();

        for output_id in output_ids {
            let Some(managed) = self.surfaces.get_mut(&output_id) else {
                continue;
            };

            if let Err(error) = managed.surface.clear() {
                errors.push(format!("output {output_id}: {}", error));
                continue;
            }

            cleared.push(output_id);
        }

        for output_id in cleared {
            self.surfaces.remove(&output_id);
        }

        self.crtc_owners
            .retain(|_, output_id| self.surfaces.contains_key(output_id));

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }
}

impl Drop for DrmSurfaceManager {
    fn drop(&mut self) {
        // Best-effort fallback for hot-unplug and partial startup teardown.
        // Explicit pause/shutdown paths call clear() while they can report errors.
        let _ = self.clear();
    }
}

/// Clears map values and retains entries whose cleanup failed.
#[cfg(test)]
fn clear_and_retain<K, V, E>(
    entries: &mut HashMap<K, V>,
    mut clear: impl FnMut(&V) -> Result<(), E>,
) -> Vec<String>
where
    K: Copy + Eq + std::hash::Hash,
    E: fmt::Display,
{
    let mut cleared = Vec::new();
    let mut errors = Vec::new();

    for (key, value) in entries.iter() {
        match clear(value) {
            Ok(()) => cleared.push(*key),
            Err(error) => errors.push(error.to_string()),
        }
    }

    for key in cleared {
        entries.remove(&key);
    }

    errors
}

#[cfg(test)]
mod cleanup_tests;
