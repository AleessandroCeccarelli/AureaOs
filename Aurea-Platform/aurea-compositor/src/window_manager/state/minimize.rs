// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! window minimization and restoration lifecycle.

use super::*;

impl WindowManager {
    /// Hides all currently visible windows on the active workspace, or restores
    /// exactly the windows hidden by the preceding Show Desktop activation.
    pub fn toggle_show_desktop(&mut self) -> bool {
        if !self.show_desktop_restore.is_empty() {
            let restore = std::mem::take(&mut self.show_desktop_restore);
            let mut changed = false;
            for surface in restore {
                changed |= self.restore_minimized_toplevel(&surface);
            }
            return changed;
        }

        let visible: Vec<WlSurface> = self
            .toplevels
            .iter()
            .filter(|window| {
                window.surface.alive()
                    && window.mapped
                    && !window.minimized
                    && window.workspace_id == self.workspace_registry.active()
                    && self.is_active_tab_member(window.surface.wl_surface())
            })
            .map(|window| window.surface.wl_surface().clone())
            .collect();

        if visible.is_empty() {
            return false;
        }
        let mut hidden = Vec::with_capacity(visible.len());
        for surface in visible {
            if self.minimize_toplevel(&surface) {
                hidden.push(surface);
            }
        }
        self.show_desktop_restore = hidden;
        !self.show_desktop_restore.is_empty()
    }

    /// Hides a mapped window without destroying its Wayland surface.
    pub fn minimize_toplevel(&mut self, surface: &WlSurface) -> bool {
        let Some(window) = self.toplevels.iter_mut().find(|window| {
            window.surface.alive()
                && window.mapped
                && window.workspace_id == self.workspace_registry.active()
                && window.surface.wl_surface() == surface
        }) else {
            return false;
        };
        // A repeated Dock/window-manager request must not replay the minimize
        // transition or trigger another workspace retile and focus handoff.
        if window.minimized {
            return false;
        }
        window.minimized = true;

        // If the minimized surface was the visible tab, promote the first
        // mapped, non-minimized member so the group keeps its tile.
        if let Some(group) = self.tab_groups.iter_mut().find(|group| {
            group.workspace_id == self.workspace_registry.active()
                && &group.active == surface
                && group.members.iter().any(|member| member == surface)
        }) && let Some(next) = group.members.iter().find(|member| {
            *member != surface
                && self.toplevels.iter().any(|candidate| {
                    candidate.surface.alive()
                        && candidate.mapped
                        && !candidate.minimized
                        && candidate.workspace_id == group.workspace_id
                        && candidate.surface.wl_surface() == *member
                })
        }) {
            group.active = next.clone();
        }
        true
    }

    /// Restores a minimized window to the active scene.
    pub fn restore_minimized_toplevel(&mut self, surface: &WlSurface) -> bool {
        let Some(window) = self.toplevels.iter_mut().find(|window| {
            window.surface.alive() && window.mapped && window.surface.wl_surface() == surface
        }) else {
            return false;
        };
        if !window.minimized {
            return false;
        }
        window.minimized = false;

        // If every other tab was minimized, the group can still point at a
        // hidden member. Make the restored surface visible again in that case;
        // otherwise preserve the user's currently selected tab.
        if let Some(group) = self.tab_groups.iter_mut().find(|group| {
            group.workspace_id == self.workspace_registry.active()
                && group.members.iter().any(|member| member == surface)
        }) {
            let active_is_visible = self.toplevels.iter().any(|candidate| {
                candidate.surface.alive()
                    && candidate.mapped
                    && !candidate.minimized
                    && candidate.workspace_id == group.workspace_id
                    && candidate.surface.wl_surface() == &group.active
            });
            if !active_is_visible {
                group.active = surface.clone();
            }
        }
        true
    }

    /// Returns minimized windows belonging to the active workspace.
    ///
    /// The Dock consumes this stable snapshot to keep minimized applications
    /// represented without exposing mutable compositor-owned window records.
    pub fn minimized_toplevels(&self) -> Vec<WlSurface> {
        self.toplevels
            .iter()
            .filter(|window| {
                window.surface.alive()
                    && window.mapped
                    && window.workspace_id == self.workspace_registry.active()
                    && window.minimized
            })
            .map(|window| window.surface.wl_surface().clone())
            .collect()
    }

    /// Returns all minimized windows across workspaces for the global Dock.
    pub fn all_minimized_toplevels(&self) -> Vec<(usize, WlSurface)> {
        self.toplevels
            .iter()
            .filter(|window| window.surface.alive() && window.mapped && window.minimized)
            .map(|window| (window.workspace, window.surface.wl_surface().clone()))
            .collect()
    }

    /// Reports whether a managed window is minimized.
    pub fn is_toplevel_minimized(&self, surface: &WlSurface) -> bool {
        self.toplevels.iter().any(|window| {
            window.surface.alive() && window.surface.wl_surface() == surface && window.minimized
        })
    }
}
