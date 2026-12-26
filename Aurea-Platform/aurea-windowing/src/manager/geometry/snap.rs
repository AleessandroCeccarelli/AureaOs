// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native half-area snapping policy.

use super::super::*;

impl WindowingService {
    /// Applies a snap decision without protocol or output handles.
    pub fn snap_window(
        &mut self,
        id: WindowId,
        work_area: WindowGeometry,
        edge: SnapEdge,
    ) -> Result<WindowGeometry, WindowingServiceError> {
        let target = work_area
            .snap_region(edge)
            .ok_or(WindowingServiceError::InvalidGeometry)?;
        let window = self
            .windows
            .get_mut(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped || window.state == WindowState::Minimized {
            return Err(WindowingServiceError::UnknownWindow);
        }
        self.restore_geometries.remove(&id);
        window.geometry = target;
        window.state = WindowState::Normal;
        window.floating = true;
        Ok(target)
    }
}
