// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-device registry for CRTC assignments and retained surfaces.

use std::collections::HashMap;
use drm::control::crtc;
use crate::output::OutputId;
use super::ManagedDrmSurface;

/// Owns the pre-handoff surface registry for one DRM device.
#[derive(Default)]
pub struct DrmSurfaceManager {
    pub(super) surfaces: HashMap<OutputId, ManagedDrmSurface>,
    pub(super) crtc_owners: HashMap<crtc::Handle, OutputId>,
}

impl DrmSurfaceManager {
    pub fn new() -> Self { Self::default() }

    pub fn get(&self, output_id: OutputId) -> Option<&ManagedDrmSurface> {
        self.surfaces.get(&output_id)
    }

    pub fn get_mut(&mut self, output_id: OutputId) -> Option<&mut ManagedDrmSurface> {
        self.surfaces.get_mut(&output_id)
    }

    /// Removes bookkeeping only after the caller disabled scanout or confirmed physical removal.
    pub(crate) fn remove(&mut self, output_id: OutputId) -> Option<ManagedDrmSurface> {
        let managed = self.surfaces.remove(&output_id)?;
        self.crtc_owners.remove(&managed.crtc());
        Some(managed)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&OutputId, &ManagedDrmSurface)> {
        self.surfaces.iter()
    }

    pub fn crtc_owner(&self, crtc: crtc::Handle) -> Option<OutputId> {
        self.crtc_owners.get(&crtc).copied()
    }

    /// Releases userspace references only after Udev confirms physical device removal.
    pub fn release_after_device_removal(&mut self) {
        self.surfaces.clear();
        self.crtc_owners.clear();
    }
}
