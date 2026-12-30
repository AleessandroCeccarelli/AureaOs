// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! First placement of a window.

use super::*;
use crate::placement::{WindowPlacementRequest, cascade_position, choose_size, dialog_position};

impl WindowingService {
    /// Gives a window its first position and size in `work_area`, the area of
    /// the display new windows go to, and returns the geometry.
    ///
    /// A window is placed once: asking again returns its current geometry.
    /// See `placement` for the policy.
    pub fn place_window(
        &mut self,
        id: WindowId,
        request: WindowPlacementRequest,
        work_area: WindowGeometry,
    ) -> Result<WindowGeometry, WindowingServiceError> {
        if !work_area.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }
        let current = self
            .windows
            .get(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?
            .geometry;
        if self.placed.contains(&id) {
            return Ok(current);
        }

        let size = choose_size(
            request.size,
            request.minimum_size,
            request.maximum_size,
            (work_area.size.width, work_area.size.height),
        );
        let parent = request
            .parent
            .filter(|parent| *parent != id)
            .and_then(|parent| self.windows.get(&parent))
            .map(|parent| parent.geometry);
        let (x, y) = match parent {
            Some(parent) => dialog_position(parent, work_area, size),
            None => {
                let position =
                    cascade_position(work_area, size, self.cascade.last(&request.app_id));
                self.cascade.opened(request.app_id.clone(), position);
                self.cascaded.insert(id, request.app_id);
                position
            }
        };
        let geometry = WindowGeometry::new(x, y, size.0, size.1);
        self.commit_window_geometry(id, geometry)?;
        self.placed.insert(id);
        Ok(geometry)
    }
}
