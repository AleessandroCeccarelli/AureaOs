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
pub(super) struct WindowGeometryManager {
    pending: Option<WindowGeometry>,
    current: Option<WindowGeometry>,
    effective_current: Option<EffectiveWindowGeometry>,
}

impl WindowGeometryManager {
    pub(super) fn stage(&mut self, geometry: WindowGeometry) {
        self.pending = Some(geometry);
    }

    /// Resolves geometry at the commit boundary using bounds from the same
    /// committed surface-tree generation.
    ///
    /// Explicit geometry is clamped only when a new value is committed.
    /// Without an explicit client value, the full tree bounds remain dynamic.
    pub(super) fn apply_pending(
        &mut self,
        surface_bounds: SurfaceTreeBounds,
    ) -> Result<EffectiveWindowGeometry, WindowGeometryError> {
        if let Some(pending) = self.pending.take() {
            let effective = surface_bounds
                .intersection(pending)
                .ok_or(WindowGeometryError::EmptyEffectiveGeometry)?;
            self.current = Some(pending);
            self.effective_current = Some(effective);
            return Ok(effective);
        }

        if self.current.is_some() {
            if let Some(effective) = self.effective_current {
                return Ok(effective);
            }
        }

        // Without an explicit client geometry, protocol defaults follow the
        // complete committed surface-tree bounds on every commit.
        let default_geometry = surface_bounds.as_geometry();
        self.effective_current = Some(default_geometry);
        Ok(default_geometry)
    }

    pub(super) fn current(&self) -> Option<WindowGeometry> {
        self.current
    }

    pub(super) fn pending(&self) -> Option<WindowGeometry> {
        self.pending
    }

    pub(super) fn effective_current(&self) -> Option<EffectiveWindowGeometry> {
        self.effective_current
    }
}
