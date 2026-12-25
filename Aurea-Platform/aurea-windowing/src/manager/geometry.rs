// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Geometry operations owned by the native windowing service.

use super::*;

impl WindowingService {
    /// Returns the geometry retained for restoring a maximized window.
    pub fn restore_geometry(&self, id: WindowId) -> Option<WindowGeometry> {
        self.restore_geometries.get(&id).copied()
    }

    pub fn set_geometry(&mut self, id: WindowId, geometry: WindowGeometry) -> Result<(), WindowingServiceError> {
        if !geometry.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }
        self.windows.get_mut(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?
            .geometry = geometry;
        Ok(())
    }

    /// Centers a registered window in a logical work area.
    /// A window larger than the work area is anchored at the origin on that axis.
    pub fn center_window_in_work_area(
        &mut self,
        id: WindowId,
        work_area: WindowGeometry,
    ) -> Result<WindowGeometry, WindowingServiceError> {
        if !work_area.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }
        let window = self.windows.get_mut(&id).ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.geometry.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }
        let offset_x = work_area.size.width.saturating_sub(window.geometry.size.width) / 2;
        let offset_y = work_area.size.height.saturating_sub(window.geometry.size.height) / 2;
        let x = work_area.x.checked_add(
            i32::try_from(offset_x).map_err(|_| WindowingServiceError::InvalidGeometry)?
        ).ok_or(WindowingServiceError::InvalidGeometry)?;
        let y = work_area.y.checked_add(
            i32::try_from(offset_y).map_err(|_| WindowingServiceError::InvalidGeometry)?
        ).ok_or(WindowingServiceError::InvalidGeometry)?;
        let geometry = WindowGeometry::new(x, y, window.geometry.size.width, window.geometry.size.height);
        window.geometry = geometry;
        Ok(geometry)
    }

    /// Relocates a window between work areas, preserving its relative center
    /// and any native maximize restore geometry.
    pub fn relocate_window_between_work_areas(
        &mut self,
        id: WindowId,
        source: WindowGeometry,
        destination: WindowGeometry,
    ) -> Result<WindowGeometry, WindowingServiceError> {
        if !source.is_valid() || !destination.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }
        let window = self.windows.get(&id).ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped || window.state == WindowState::Minimized {
            return Err(WindowingServiceError::UnknownWindow);
        }
        let was_maximized = self.restore_geometries.contains_key(&id);
        let placement = if was_maximized {
            *self.restore_geometries.get(&id).ok_or(WindowingServiceError::UnknownWindow)?
        } else {
            window.geometry
        };
        if !placement.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }

        let width = placement.size.width.min(destination.size.width);
        let height = placement.size.height.min(destination.size.height);
        let center_x = i64::from(placement.x) + i64::from(placement.size.width) / 2;
        let center_y = i64::from(placement.y) + i64::from(placement.size.height) / 2;
        let relative_x = (center_x - i64::from(source.x)).clamp(0, i64::from(source.size.width));
        let relative_y = (center_y - i64::from(source.y)).clamp(0, i64::from(source.size.height));
        let mapped_x = i64::from(destination.x)
            + relative_x * i64::from(destination.size.width) / i64::from(source.size.width)
            - i64::from(width) / 2;
        let mapped_y = i64::from(destination.y)
            + relative_y * i64::from(destination.size.height) / i64::from(source.size.height)
            - i64::from(height) / 2;
        let x = mapped_x.clamp(
            i64::from(destination.x),
            i64::from(destination.x) + i64::from(destination.size.width) - i64::from(width),
        );
        let y = mapped_y.clamp(
            i64::from(destination.y),
            i64::from(destination.y) + i64::from(destination.size.height) - i64::from(height),
        );
        let geometry = WindowGeometry::new(
            i32::try_from(x).map_err(|_| WindowingServiceError::InvalidGeometry)?,
            i32::try_from(y).map_err(|_| WindowingServiceError::InvalidGeometry)?,
            width,
            height,
        );

        if was_maximized {
            self.restore_geometries.insert(id, geometry);
            self.windows.get_mut(&id).ok_or(WindowingServiceError::UnknownWindow)?.geometry = destination;
        } else {
            self.windows.get_mut(&id).ok_or(WindowingServiceError::UnknownWindow)?.geometry = geometry;
        }
        Ok(if was_maximized { destination } else { geometry })
    }

    /// Applies a native snap decision without protocol or output handles.
    pub fn snap_window(
        &mut self,
        id: WindowId,
        work_area: WindowGeometry,
        edge: SnapEdge,
    ) -> Result<WindowGeometry, WindowingServiceError> {
        let target = work_area.snap_region(edge).ok_or(WindowingServiceError::InvalidGeometry)?;
        let window = self.windows.get_mut(&id).ok_or(WindowingServiceError::UnknownWindow)?;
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
