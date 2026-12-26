// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Maps window and restore geometry between logical output work areas.

use super::super::*;
use crate::WindowRelocation;

impl WindowingService {
    /// Calculates an output relocation without mutating the windowing service.
    pub fn plan_window_relocation(
        &self,
        id: WindowId,
        source: WindowGeometry,
        destination: WindowGeometry,
    ) -> Result<WindowRelocation, WindowingServiceError> {
        if !source.is_valid() || !destination.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }
        let window = self
            .windows
            .get(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped || window.state == WindowState::Minimized {
            return Err(WindowingServiceError::UnknownWindow);
        }
        let previous_restore = self.restore_geometries.get(&id).copied();
        let placement = previous_restore.unwrap_or(window.geometry);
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
        let restore_geometry = WindowGeometry::new(
            i32::try_from(x).map_err(|_| WindowingServiceError::InvalidGeometry)?,
            i32::try_from(y).map_err(|_| WindowingServiceError::InvalidGeometry)?,
            width,
            height,
        );
        Ok(WindowRelocation {
            window_id: id,
            expected_geometry: window.geometry,
            expected_restore_geometry: previous_restore,
            geometry: if previous_restore.is_some() {
                destination
            } else {
                restore_geometry
            },
            restore_geometry: previous_restore.map(|_| restore_geometry),
        })
    }

    /// Commits a previously planned relocation only if the source state is unchanged.
    pub fn commit_window_relocation(
        &mut self,
        plan: WindowRelocation,
    ) -> Result<WindowGeometry, WindowingServiceError> {
        let window = self
            .windows
            .get(&plan.window_id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped
            || window.state == WindowState::Minimized
            || window.geometry != plan.expected_geometry
            || self.restore_geometries.get(&plan.window_id).copied()
                != plan.expected_restore_geometry
        {
            return Err(WindowingServiceError::UnknownWindow);
        }
        if let Some(restore) = plan.restore_geometry {
            self.restore_geometries.insert(plan.window_id, restore);
        }
        self.windows
            .get_mut(&plan.window_id)
            .ok_or(WindowingServiceError::UnknownWindow)?
            .geometry = plan.geometry;
        Ok(plan.geometry)
    }

    /// Compatibility operation that plans and immediately commits a relocation.
    pub fn relocate_window_between_work_areas(
        &mut self,
        id: WindowId,
        source: WindowGeometry,
        destination: WindowGeometry,
    ) -> Result<WindowGeometry, WindowingServiceError> {
        let plan = self.plan_window_relocation(id, source, destination)?;
        self.commit_window_relocation(plan)
    }
}
