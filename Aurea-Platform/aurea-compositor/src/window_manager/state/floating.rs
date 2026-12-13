// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! floating-window attachment policy.

use super::*;

impl WindowManager {
    pub fn set_toplevel_floating(&mut self, surface: &WlSurface, floating: bool) -> bool {
        let Some(index) = self
            .toplevels
            .iter()
            .position(|window| window.surface.wl_surface() == surface && window.surface.alive())
        else {
            return false;
        };
    
        // Pointer motion can request the same floating state on every sample.
        // Keep this transition idempotent and avoid repeatedly touching tab
        // group membership after the first detach.
        if self.toplevels[index].floating == floating {
            return true;
        }
    
        // Detaching a tab from tiling must also detach it from its tab group.
        // Otherwise the remaining group can retain an active member that is
        // excluded from the tile list, making the entire group disappear.
        if floating {
            self.detach_from_tab_group(surface);
            self.detach_from_snap_group(surface);
        }
    
        self.toplevels[index].floating = floating;
        true
    }

    /// Reports whether a managed window is currently detached from tiling.
    pub fn is_toplevel_floating(&self, surface: &WlSurface) -> Option<bool> {
        self.toplevels
            .iter()
            .find(|window| window.surface.wl_surface() == surface && window.surface.alive())
            .map(|window| window.floating)
    }
}
