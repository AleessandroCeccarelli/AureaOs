// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! state operations for the compositor window manager.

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

    /// Hides a mapped window without destroying its Wayland surface.
    pub fn minimize_toplevel(&mut self, surface: &WlSurface) -> bool {
        let Some(window) = self.toplevels.iter_mut().find(|window| {
            window.surface.alive()
                && window.mapped
                && window.workspace == self.active_workspace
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
            group.workspace == self.active_workspace
                && &group.active == surface
                && group.members.iter().any(|member| member == surface)
        }) {
            if let Some(next) = group.members.iter().find(|member| {
                *member != surface
                    && self.toplevels.iter().any(|candidate| {
                        candidate.surface.alive()
                            && candidate.mapped
                            && !candidate.minimized
                            && candidate.workspace == group.workspace
                            && candidate.surface.wl_surface() == *member
                    })
            }) {
                group.active = next.clone();
            }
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
            group.workspace == self.active_workspace
                && group.members.iter().any(|member| member == surface)
        }) {
            let active_is_visible = self.toplevels.iter().any(|candidate| {
                candidate.surface.alive()
                    && candidate.mapped
                    && !candidate.minimized
                    && candidate.workspace == group.workspace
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
                    && window.workspace == self.active_workspace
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

    /// Maximizes a window inside its output work area and remembers its geometry.
    pub fn maximize_toplevel(&mut self, surface: &WlSurface, work_area: TileRect) -> bool {
        let Some(window) = self.toplevels.iter_mut().find(|window| {
            window.surface.alive()
                && window.mapped
                && !window.minimized
                && window.workspace == self.active_workspace
                && window.surface.wl_surface() == surface
        }) else {
            return false;
        };
        // Do not resend maximize configures when the window is already
        // maximized; its saved geometry is the authoritative restore state.
        if window.restore_geometry.is_some() {
            return false;
        }
        {
            let geometry = Window::new_wayland_window(window.surface.clone()).geometry();
            window.restore_geometry = Some((window.location, geometry.size));
        }
        let width = work_area.width.max(Self::MIN_WINDOW_WIDTH);
        let height = work_area.height.max(Self::MIN_WINDOW_HEIGHT);
        window.location = Point::from((work_area.x, work_area.y));
        window.surface.with_pending_state(|state| {
            state.size = Some(Size::from((width, height)));
            state.states.set(smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State::Maximized);
        });
        window.surface.send_configure();
        true
    }

    /// Restores a maximized window to the geometry saved before maximization.
    pub fn restore_maximized_toplevel(&mut self, surface: &WlSurface) -> bool {
        let Some(window) = self.toplevels.iter_mut().find(|window| {
            window.surface.alive()
                && window.mapped
                && !window.minimized
                && window.workspace == self.active_workspace
                && window.surface.wl_surface() == surface
        }) else {
            return false;
        };
        let Some((location, size)) = window.restore_geometry.take() else {
            return false;
        };
        window.location = location;
        window.surface.with_pending_state(|state| {
            state.size = Some(size);
            state.states.unset(smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State::Maximized);
        });
        window.surface.send_configure();
        true
    }

    /// Returns whether a window currently has a saved maximized geometry.
    pub fn is_toplevel_maximized(&self, surface: &WlSurface) -> bool {
        self.toplevels.iter().any(|window| {
            window.surface.alive()
                && window.surface.wl_surface() == surface
                && window.restore_geometry.is_some()
        })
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

        if self.toplevels[index].workspace != self.active_workspace {
            return false;
        }

        let toplevel = self.toplevels.remove(index);
        self.toplevels.push(toplevel);
        true
    }

    /// Swaps two mapped windows in the active workspace's tile insertion order.
    ///
    /// This order is independent from visual stacking, so changing the tile
    /// arrangement does not unexpectedly raise or lower either application.
}
