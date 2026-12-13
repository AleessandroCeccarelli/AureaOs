// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! window stacking order operations.

use super::*;

impl WindowManager {
        /// Raises a managed toplevel to the top of its workspace's stacking order.
        ///
        /// The vector remains bottom-to-top, matching scene rendering and hit testing.
        /// Returns false for unmanaged surfaces or windows on another workspace.
        pub fn raise_toplevel(&mut self, surface: &WlSurface) -> bool {
            self.remove_dead_toplevels();
    
            let Some(index) = self
                .toplevels
                .iter()
                .position(|toplevel| toplevel.surface.wl_surface() == surface)
            else {
                return false;
            };
    
            if self.toplevels[index].workspace != self.active_workspace {
                return false;
            }
    
            let toplevel = self.toplevels.remove(index);
            self.toplevels.push(toplevel);
            true
        }
}
