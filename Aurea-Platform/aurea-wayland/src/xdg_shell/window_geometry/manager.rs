// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pending/current window geometry and commit-boundary promotion.

use super::WindowGeometry;

/// Owns double-buffered geometry for one xdg_surface.
///
/// None means the client has never explicitly set geometry; in that case the
/// effective bounds are derived from the surface tree by the surface domain.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct WindowGeometryManager {
    pending: Option<WindowGeometry>,
    current: Option<WindowGeometry>,
}

impl WindowGeometryManager {
    pub(super) fn stage(&mut self, geometry: WindowGeometry) {
        self.pending = Some(geometry);
    }

    /// Atomically promotes the latest pending value at wl_surface.commit.
    pub(super) fn apply_pending(&mut self) {
        if let Some(geometry) = self.pending.take() {
            self.current = Some(geometry);
        }
    }

    pub(super) fn current(&self) -> Option<WindowGeometry> {
        self.current
    }

    pub(super) fn pending(&self) -> Option<WindowGeometry> {
        self.pending
    }
}
