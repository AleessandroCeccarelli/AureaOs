// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Data retained while a legacy DRM surface is awaiting presenter handoff.

use drm::control::{connector, crtc, Mode};
use smithay::backend::drm::DrmSurface;

use crate::{drm::output::DrmModeInfo, output::OutputId};

/// A physical output and its transitional Smithay KMS surface.
pub struct ManagedDrmSurface {
    pub(super) output_id: OutputId,
    pub(super) connector: connector::Handle,
    pub(super) native_modes: Vec<(DrmModeInfo, Mode)>,
    pub(super) surface: DrmSurface,
}

impl ManagedDrmSurface {
    pub fn output_id(&self) -> OutputId { self.output_id }
    pub fn connector(&self) -> connector::Handle { self.connector }
    pub fn crtc(&self) -> crtc::Handle { self.surface.crtc() }
    pub fn native_modes(&self) -> &[(DrmModeInfo, Mode)] { &self.native_modes }
    pub fn surface(&self) -> &DrmSurface { &self.surface }

    /// Grants the server lifecycle exclusive mutable access for explicit KMS cleanup.
    pub(crate) fn surface_mut(&mut self) -> &mut DrmSurface { &mut self.surface }
}

/// Minimal KMS configuration needed to recreate a consumed legacy surface.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DrmSurfaceRecovery {
    pub(crate) crtc: crtc::Handle,
    pub(crate) connector: connector::Handle,
    pub(crate) mode: Mode,
}

/// Exclusive handoff of an idle legacy surface to the transitional presenter.
pub(crate) struct DrmSurfaceTransfer {
    pub(crate) connector: connector::Handle,
    pub(crate) native_modes: Vec<(DrmModeInfo, Mode)>,
    pub(crate) recovery: DrmSurfaceRecovery,
    pub(crate) surface: DrmSurface,
}
