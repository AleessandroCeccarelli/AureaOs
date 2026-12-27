// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pending/current window geometry and effective-bound resolution.

use super::{
    EffectiveWindowGeometry,
    SurfaceTreeBounds,
    WindowGeometry,
    state::WindowGeometryError,
};

/// Owns double-buffered geometry for one xdg_surface.
///
/// None means the client has never explicitly set geometry; in that case the
/// effective bounds follow the committed surface tree dynamically.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::xdg_shell) struct WindowGeometryManager {
    pending: Option<WindowGeometry>,
    current: Option<WindowGeometry>,
    effective_current: Option<EffectiveWindowGeometry>,
}

impl WindowGeometryManager {
    pub(in crate::xdg_shell) fn stage(&mut self, geometry: WindowGeometry) {
        self.pending = Some(geometry);
    }

    /// Promotes the latest explicit value at wl_surface.commit.
    ///
    /// The effective rectangle is invalidated and must be resolved against
    /// bounds from the same committed surface-tree generation.
    pub(in crate::xdg_shell) fn apply_pending(&mut self) {
        if let Some(geometry) = self.pending.take() {
            self.current = Some(geometry);
            self.effective_current = None;
        }
    }

    /// Resolves effective geometry using bounds from the committed surface
    /// tree. Explicit geometry is clamped only after a new explicit value is
    /// committed; implicit full-tree geometry remains dynamic on every commit.
    pub(in crate::xdg_shell) fn resolve_effective(
        &mut self,
        surface_bounds: SurfaceTreeBounds,
    ) -> Result<EffectiveWindowGeometry, WindowGeometryError> {
        if let Some(current) = self.current {
            if let Some(effective) = self.effective_current {
                return Ok(effective);
            }

            let effective = surface_bounds
                .intersection(current)
                .ok_or(WindowGeometryError::EmptyEffectiveGeometry)?;
            self.effective_current = Some(effective);
            return Ok(effective);
        }

        let default_geometry = surface_bounds.as_geometry();
        self.effective_current = Some(default_geometry);
        Ok(default_geometry)
    }

    pub(in crate::xdg_shell) fn current(&self) -> Option<WindowGeometry> {
        self.current
    }

    pub(in crate::xdg_shell) fn pending(&self) -> Option<WindowGeometry> {
        self.pending
    }

    pub(in crate::xdg_shell) fn effective_current(&self) -> Option<EffectiveWindowGeometry> {
        self.effective_current
    }
}
