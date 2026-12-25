// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! queries operations for the compositor window manager.

use super::*;

impl WindowManager {
    /// Projects the legacy protocol adapter's current logical geometry into
    /// the protocol-independent AureaOS window model.
    ///
    /// This is a migration bridge only: the native service receives plain
    /// integer geometry and never retains a Smithay or Wayland object.
    pub(crate) fn native_geometry_for_surface(
        &self,
        surface: &WlSurface,
    ) -> Option<aurea_windowing::WindowGeometry> {
        let toplevel = self.toplevels.iter().find(|window| {
            window.surface.alive() && window.surface.wl_surface() == surface
        })?;
        let geometry = Window::new_wayland_window(toplevel.surface.clone()).geometry();
        if geometry.size.w <= 0 || geometry.size.h <= 0 {
            return None;
        }
        let width = u32::try_from(geometry.size.w).ok()?;
        let height = u32::try_from(geometry.size.h).ok()?;
        Some(aurea_windowing::WindowGeometry::new(
            toplevel.location.x.saturating_add(geometry.loc.x),
            toplevel.location.y.saturating_add(geometry.loc.y),
            width,
            height,
        ))
    }

    /// Resolves a live protocol toplevel resource for the narrow rendering adapter.
    /// Window membership, order and geometry are never derived from this lookup.
    pub(crate) fn toplevel_for_surface(&self, surface: &WlSurface) -> Option<&ToplevelSurface> {
        self.toplevels
            .iter()
            .find(|window| window.surface.alive() && window.surface.wl_surface() == surface)
            .map(|window| &window.surface)
    }

    /// Builds the authoritative Dock projection from every live mapped toplevel.
    /// Window identity is compositor-assigned; app metadata remains client-provided.
    pub fn dock_window_snapshots(
        &self,
        focused_surface: Option<&wayland_server::protocol::wl_surface::WlSurface>,
    ) -> Vec<aurea_desktop_api::desktop::DockWindowSnapshot> {
        self.toplevels
            .iter()
            .filter(|window| window.surface.alive() && window.mapped)
            .map(|window| {
                let (app_id, title) = smithay::wayland::compositor::with_states(
                    window.surface.wl_surface(),
                    |states| {
                        states
                            .data_map
                            .get::<smithay::wayland::shell::xdg::XdgToplevelSurfaceData>()
                            .map(|data| {
                                let data = data.lock().unwrap();
                                (
                                    data.app_id.clone().unwrap_or_default(),
                                    data.title.clone().unwrap_or_default(),
                                )
                            })
                            .unwrap_or_default()
                    },
                );
                aurea_desktop_api::desktop::DockWindowSnapshot {
                    window_id: window.dock_window_id,
                    app_id,
                    title,
                    workspace_id: window.workspace_id.get(),
                    workspace: window.workspace,
                    focused: focused_surface
                        .is_some_and(|focused| focused == window.surface.wl_surface()),
                    minimized: window.minimized,
                }
            })
            .collect()
    }

    /// Resolves the legacy Dock presentation identity for a protocol surface.
    /// This ID remains presentation metadata until Dock ownership is migrated.
    pub(crate) fn dock_window_id_for_surface(&self, surface: &WlSurface) -> Option<u64> {
        self.toplevels
            .iter()
            .find(|window| window.surface.alive() && window.surface.wl_surface() == surface)
            .map(|window| window.dock_window_id)
    }

    /// Resolves a compositor-assigned Dock identity to its live Wayland surface.
    ///
    /// The workspace and minimized state are returned with the surface so the
    /// Dock can activate the exact window without trusting client app metadata.
    pub fn dock_window_target(&self, window_id: u64) -> Option<(usize, WlSurface, bool)> {
        self.toplevels
            .iter()
            .find(|window| {
                window.dock_window_id == window_id && window.surface.alive() && window.mapped
            })
            .map(|window| {
                (
                    window.workspace,
                    window.surface.wl_surface().clone(),
                    window.minimized,
                )
            })
    }

    pub fn window_count(&self) -> usize {
        self.toplevels
            .iter()
            .filter(|toplevel| toplevel.surface.alive())
            .count()
    }

    /// Returns the number of currently mapped toplevels.
    pub fn mapped_window_count(&self) -> usize {
        self.toplevels
            .iter()
            .filter(|toplevel| toplevel.surface.alive() && toplevel.mapped)
            .count()
    }

    /// Returns the alive, mapped toplevels on the active workspace.
    ///
    /// Windows on inactive workspaces remain managed but are excluded from
    /// operations that select a visible window, such as initial placement.
    pub fn mapped_toplevels(&self) -> impl Iterator<Item = &ToplevelSurface> {
        self.toplevels
            .iter()
            .filter(|toplevel| {
                toplevel.surface.alive()
                    && toplevel.mapped
                    && toplevel.workspace_id == self.workspace_registry.active()
                    && !toplevel.minimized
            })
            .map(|toplevel| &toplevel.surface)
    }

    /// Returns mapped toplevels and their logical positions in registration order.
    pub(crate) fn mapped_toplevels_with_location(
        &self,
    ) -> impl Iterator<Item = (&ToplevelSurface, Point<i32, smithay::utils::Logical>)> {
        self.toplevels
            .iter()
            .filter(|toplevel| {
                toplevel.surface.alive()
                    && toplevel.mapped
                    && toplevel.workspace_id == self.workspace_registry.active()
                    && !toplevel.minimized
            })
            .map(|toplevel| (&toplevel.surface, toplevel.location))
    }

    /// Returns only the visible toplevel from each tab group for composition.
    /// The complete mapped list remains available to focus and Exposé logic.
    pub(crate) fn visible_toplevels_with_location(
        &self,
    ) -> impl Iterator<Item = (&ToplevelSurface, Point<i32, smithay::utils::Logical>)> {
        self.mapped_toplevels_with_location()
            .filter(|(surface, _)| self.is_active_tab_member(surface.wl_surface()))
    }

    /// Returns visible toplevels with their stable Dock identities.
    pub(crate) fn visible_toplevels_with_dock_id_location(
        &self,
    ) -> impl Iterator<Item = (&ToplevelSurface, Point<i32, smithay::utils::Logical>, u64)> {
        self.toplevels
            .iter()
            .filter(|window| {
                window.surface.alive()
                    && window.mapped
                    && window.workspace_id == self.workspace_registry.active()
                    && !window.minimized
                    && self.is_active_tab_member(window.surface.wl_surface())
            })
            .map(|window| (&window.surface, window.location, window.dock_window_id))
    }

    /// Reports whether the topmost mapped window on the active workspace is fullscreen.
    pub(crate) fn active_window_is_fullscreen(&self) -> bool {
        use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;

        self.visible_toplevels_with_location()
            .last()
            .is_some_and(|(surface, _)| {
                surface
                    .current_state()
                    .states
                    .contains(xdg_toplevel::State::Fullscreen)
            })
    }

    /// Returns the topmost mapped toplevel on the active workspace.
    pub(crate) fn active_workspace_surface(&self) -> Option<WlSurface> {
        self.toplevels
            .iter()
            .rev()
            .find(|toplevel| {
                toplevel.surface.alive()
                    && toplevel.mapped
                    && toplevel.workspace_id == self.workspace_registry.active()
                    && !toplevel.minimized
                    && self.is_active_tab_member(toplevel.surface.wl_surface())
            })
            .map(|toplevel| toplevel.surface.wl_surface().clone())
    }
}
