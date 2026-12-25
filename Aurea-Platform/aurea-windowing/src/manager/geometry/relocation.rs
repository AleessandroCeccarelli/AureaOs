// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Maps window and restore geometry between logical output work areas.

use super::super::*;

impl WindowingService {
    /// Relocates a window while preserving its relative center and maximize restore geometry.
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
}
