// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Handing a window to the placement policy when it becomes visible.
//!
//! Where a window goes is decided by `aurea-windowing`; this module only
//! translates the surfaces the client named into windows.

use std::hash::Hash;

use aurea_windowing::{WindowGeometry, WindowPlacementRequest};

use super::bridge::WindowBridge;

/// What the client said about its window, in terms of surfaces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacementRequest<S> {
    pub app_id: Option<String>,
    /// The surface of the window this one is a dialog of.
    pub parent: Option<S>,
    pub size: Option<(u32, u32)>,
    pub minimum_size: Option<(u32, u32)>,
    pub maximum_size: Option<(u32, u32)>,
}

impl<S> Default for PlacementRequest<S> {
    fn default() -> Self {
        Self {
            app_id: None,
            parent: None,
            size: None,
            minimum_size: None,
            maximum_size: None,
        }
    }
}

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
        let Some(window) = self.window_of(surface) else {
            return false;
        };
        if let Some(area) = work_area {
            let request = WindowPlacementRequest {
                app_id: request.app_id,
                parent: request
                    .parent
                    .as_ref()
                    .and_then(|parent| self.window_of(parent)),
                size: request.size,
                minimum_size: request.minimum_size,
                maximum_size: request.maximum_size,
            };
            if self
                .windowing_mut()
                .place_window(window, request, area)
                .is_err()
            {
                return false;
            }
        }
        self.windowing_mut().map_window(window).is_ok()
    }
}
