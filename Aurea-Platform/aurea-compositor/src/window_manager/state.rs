// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! state operations for the compositor window manager.

use super::*;

mod visibility;
mod maximize;
mod stacking;

impl WindowManager {














    /// Requests the standard XDG close event for a managed toplevel.
    pub fn close_toplevel(&self, surface: &WlSurface) -> bool {
        let Some(window) = self
            .toplevels
            .iter()
            .find(|window| window.surface.alive() && window.surface.wl_surface() == surface)
        else {
            return false;
        };
        window.surface.send_close();
        true
    }








}
