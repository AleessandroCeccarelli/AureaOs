// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! tiling operations for the compositor window manager.

use super::*;

impl WindowManager {
    pub fn swap_tiling_order(&mut self, first: &WlSurface, second: &WlSurface) -> bool {
        if first == second {
            return false;
        }

        self.remove_dead_toplevels();
        let first_index = self.toplevels.iter().position(|window| {
            window.surface.wl_surface() == first
                && window.mapped
                && window.workspace == self.active_workspace
        });
        let second_index = self.toplevels.iter().position(|window| {
            window.surface.wl_surface() == second
                && window.mapped
                && window.workspace == self.active_workspace
        });

        let (Some(first_index), Some(second_index)) = (first_index, second_index) else {
            return false;
        };

        let first_order = self.toplevels[first_index].tiling_order;
        self.toplevels[first_index].tiling_order = self.toplevels[second_index].tiling_order;
        self.toplevels[second_index].tiling_order = first_order;
        true
    }

    /// Returns mapped logical tiles in tile order. A tab group contributes
    /// exactly one entry: its currently active member.
    pub(crate) fn mapped_toplevels_for_tiling(
        &self,
    ) -> Vec<(&ToplevelSurface, Point<i32, smithay::utils::Logical>)> {
        let mut windows: Vec<_> = self
            .toplevels
            .iter()
            .filter(|window| {
                window.surface.alive()
                    && window.mapped
                    && window.workspace == self.active_workspace
                    && !window.floating
                    && !window.minimized
                    && window.restore_geometry.is_none()
                    && self.is_active_tab_member(window.surface.wl_surface())
            })
            .collect();
        windows.sort_unstable_by_key(|window| window.tiling_order);
        windows
            .into_iter()
            .map(|window| (&window.surface, window.location))
            .collect()
    }

    /// Reports whether a surface is the visible member of its active-workspace group.
    pub(crate) fn is_active_tab_member(&self, surface: &WlSurface) -> bool {
        self.tab_group_for_surface(surface)
            .is_none_or(|group| group.active() == surface)
    }

    /// Returns all members of the group containing a surface, or the surface
    /// itself when it is not grouped. The returned handles are owned snapshots.
    fn geometry_targets_for_surface(&self, surface: &WlSurface) -> Vec<WlSurface> {
        self.tab_group_for_surface(surface)
            .map(|group| group.members().to_vec())
            .unwrap_or_else(|| vec![surface.clone()])
    }

    /// Returns the active-workspace geometry needed to begin a window move.
    ///
    /// The position is the compositor-owned toplevel origin, while the size
    /// comes from the current XDG window geometry. Unmapped, dead, and
    /// background-workspace surfaces are deliberately excluded.
    pub(crate) fn mapped_toplevel_drag_geometry(
        &self,
        surface: &WlSurface,
    ) -> Option<((i32, i32), (i32, i32))> {
        let toplevel = self.toplevels.iter().find(|window| {
            window.surface.alive()
                && window.mapped
                && window.workspace == self.active_workspace
                && window.surface.wl_surface() == surface
        })?;
        let geometry = Window::new_wayland_window(toplevel.surface.clone()).geometry();
        if geometry.size.w <= 0 || geometry.size.h <= 0 {
            return None;
        }
        Some((
            (toplevel.location.x, toplevel.location.y),
            (geometry.size.w, geometry.size.h),
        ))
    }

    /// Sets the logical position of a managed toplevel.
    ///
    /// Returns `false` when the surface is not a managed toplevel.
}
