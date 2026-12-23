// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! window stacking order operations.

use super::*;

impl WindowManager {
    /// Returns the next visible toplevel in stacking order on the active workspace.
    /// The order wraps and excludes minimized, dead and inactive tab members.
    pub fn adjacent_toplevel_surface(
        &self,
        current: Option<&WlSurface>,
        forward: bool,
    ) -> Option<WlSurface> {
        let visible: Vec<&WlSurface> = self
            .toplevels
            .iter()
            .filter(|window| {
                window.surface.alive()
                    && window.mapped
                    && !window.minimized
                    && window.workspace_id == self.workspace_registry.active()
                    && self.is_active_tab_member(window.surface.wl_surface())
            })
            .map(|window| window.surface.wl_surface())
            .collect();

        if visible.is_empty() {
            return None;
        }
        if visible.len() == 1 {
            return Some(visible[0].clone());
        }

        let current_index =
            current.and_then(|surface| visible.iter().position(|candidate| *candidate == surface));
        let next_index = match (current_index, forward) {
            (Some(index), true) => (index + 1) % visible.len(),
            (Some(index), false) => (index + visible.len() - 1) % visible.len(),
            (None, true) => visible.len() - 1,
            (None, false) => 0,
        };
        Some(visible[next_index].clone())
    }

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

        if self.toplevels[index].workspace_id != self.workspace_registry.active() {
            return false;
        }

        let toplevel = self.toplevels.remove(index);
        self.toplevels.push(toplevel);
        true
    }
}
