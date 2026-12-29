// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The window under a point.

use std::hash::Hash;

use aurea_windowing::{WindowId, WindowState};

use crate::service::window_bridge::WindowBridge;

/// A window under a point, with the point in the window's own coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowHit<S> {
    pub window: WindowId,
    pub surface: S,
    pub local_x: f64,
    pub local_y: f64,
}

/// The topmost visible window at (`x`, `y`) on the active workspace.
/// Minimized windows and windows without a surface are never hit.
pub fn window_at<S: Clone + Eq + Hash>(
    bridge: &WindowBridge<S>,
    x: f64,
    y: f64,
) -> Option<WindowHit<S>> {
    bridge
        .windowing()
        .snapshot()
        .into_iter()
        .rev()
        .find_map(|window| {
            if window.state == WindowState::Minimized {
                return None;
            }
            let left = f64::from(window.geometry.x);
            let top = f64::from(window.geometry.y);
            let right = left + f64::from(window.geometry.size.width);
            let bottom = top + f64::from(window.geometry.size.height);
            if x < left || x >= right || y < top || y >= bottom {
                return None;
            }
            let surface = bridge.surface_of(window.id)?.clone();
            Some(WindowHit {
                window: window.id,
                surface,
                local_x: x - left,
                local_y: y - top,
            })
        })
}
