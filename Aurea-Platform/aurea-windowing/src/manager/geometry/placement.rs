// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Initial placement and committed geometry updates.

use super::super::*;

impl WindowingService {
    pub fn restore_geometry(&self, id: WindowId) -> Option<WindowGeometry> {
        self.restore_geometries.get(&id).copied()
    }

    /// Commits geometry reported by the protocol adapter after a client configure.
    ///
    /// The operation updates only the current geometry. A saved pre-maximize
    /// restore geometry remains owned by this service until an explicit restore
    /// transition consumes it.
    pub fn commit_window_geometry(
        &mut self,
        id: WindowId,
        geometry: WindowGeometry,
    ) -> Result<(), WindowingServiceError> {
        if !geometry.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }
        self.windows
            .get_mut(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?
            .geometry = geometry;
        Ok(())
    }

    /// Centers a registered window in a logical work area.
    /// Oversized windows are anchored at the origin on that axis.
    pub fn center_window_in_work_area(
        &mut self,
        id: WindowId,
        work_area: WindowGeometry,
    ) -> Result<WindowGeometry, WindowingServiceError> {
        if !work_area.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }
        let window = self
            .windows
            .get_mut(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.geometry.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }
        let offset_x = work_area
            .size
            .width
            .saturating_sub(window.geometry.size.width)
            / 2;
        let offset_y = work_area
            .size
            .height
            .saturating_sub(window.geometry.size.height)
            / 2;
        let x = work_area
            .x
            .checked_add(
                i32::try_from(offset_x).map_err(|_| WindowingServiceError::InvalidGeometry)?,
            )
            .ok_or(WindowingServiceError::InvalidGeometry)?;
        let y = work_area
            .y
            .checked_add(
                i32::try_from(offset_y).map_err(|_| WindowingServiceError::InvalidGeometry)?,
            )
            .ok_or(WindowingServiceError::InvalidGeometry)?;
        let geometry = WindowGeometry::new(
            x,
            y,
            window.geometry.size.width,
            window.geometry.size.height,
        );
        window.geometry = geometry;
        Ok(geometry)
    }
}
