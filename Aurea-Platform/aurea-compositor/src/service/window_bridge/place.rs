// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Giving a window its first position when it becomes visible.

use std::hash::Hash;

use aurea_windowing::WindowGeometry;

use super::{
    bridge::WindowBridge,
    placement::{PlacementRequest, cascade_position, choose_size, dialog_position},
};

impl<S: Clone + Eq + Hash> WindowBridge<S> {
    /// The window has content: place it the first time, then show it.
    ///
    /// `work_area` is where new windows go (the display the pointer is on).
    /// Without one the window keeps its placeholder geometry. A window that
    /// becomes visible again after being hidden keeps where it was.
    pub fn surface_mapped_placed(
        &mut self,
        surface: &S,
        request: PlacementRequest<S>,
        work_area: Option<WindowGeometry>,
    ) -> bool {
        if let Some(window) = self.window_of(surface)
            && !self.placed.contains(&window)
            && let Some(area) = work_area
        {
            self.place(window, request, area);
            self.placed.insert(window);
        }
        self.surface_mapped(surface)
    }

    fn place(
        &mut self,
        window: aurea_windowing::WindowId,
        request: PlacementRequest<S>,
        area: WindowGeometry,
    ) {
        let size = choose_size(
            request.size,
            request.minimum_size,
            request.maximum_size,
            (area.size.width, area.size.height),
        );
        let parent = request
            .parent
            .as_ref()
            .and_then(|parent| self.window_of(parent))
            .and_then(|parent| self.windowing().window(parent))
            .map(|parent| parent.geometry);
        let (x, y) = match parent {
            Some(parent) => dialog_position(parent, area, size),
            None => {
                let position = cascade_position(area, size, self.cascade.last(&request.app_id));
                self.cascade.opened(request.app_id.clone(), position);
                self.cascaded.insert(window, request.app_id);
                position
            }
        };
        let _ = self
            .windowing_mut()
            .commit_window_geometry(window, WindowGeometry::new(x, y, size.0, size.1));
    }
}
