// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit ownership transfer and recovery for the remaining legacy presenter adapter.

use drm::control::{connector, Mode};
use crate::{drm::{device::DrmDevice, output::DrmModeInfo}, output::OutputId};
use super::{DrmSurfaceManager, DrmSurfaceManagerError, DrmSurfaceRecovery, DrmSurfaceTransfer, ManagedDrmSurface};

impl DrmSurfaceManager {
    /// Transfers a surface to the transitional presenter and retains exact recovery metadata.
    pub(crate) fn take_for_smithay(
        &mut self,
        output_id: OutputId,
    ) -> Result<DrmSurfaceTransfer, DrmSurfaceManagerError> {
        let managed = self.surfaces.remove(&output_id)
            .ok_or(DrmSurfaceManagerError::MissingSurface(output_id))?;
        self.crtc_owners.remove(&managed.crtc());

        let ManagedDrmSurface { connector, native_modes, surface, .. } = managed;
        let recovery = DrmSurfaceRecovery {
            crtc: surface.crtc(),
            connector,
            mode: surface.current_mode(),
        };

        Ok(DrmSurfaceTransfer { connector, native_modes, recovery, surface })
    }

    /// Recreates a consumed legacy surface after presenter construction fails.
    pub(crate) fn restore_after_failed_smithay_handoff(
        &mut self,
        device: &mut DrmDevice,
        output_id: OutputId,
        connector: connector::Handle,
        native_modes: Vec<(DrmModeInfo, Mode)>,
        recovery: DrmSurfaceRecovery,
    ) -> Result<(), DrmSurfaceManagerError> {
        if self.surfaces.contains_key(&output_id) {
            return Err(DrmSurfaceManagerError::SurfaceAlreadyManaged(output_id));
        }
        if self.crtc_owners.contains_key(&recovery.crtc) {
            return Err(DrmSurfaceManagerError::DuplicateCrtc(recovery.crtc));
        }

        let surface = device.recreate_surface(recovery).map_err(|error| {
            DrmSurfaceManagerError::SurfaceCreation { output_id, message: error.to_string() }
        })?;
        let managed = ManagedDrmSurface { output_id, connector, native_modes, surface };
        self.crtc_owners.insert(recovery.crtc, output_id);
        self.surfaces.insert(output_id, managed);
        Ok(())
    }
}
