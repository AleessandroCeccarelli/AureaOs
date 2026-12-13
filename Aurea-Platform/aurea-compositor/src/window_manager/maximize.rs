// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! maximize and restore geometry operations.

use super::*;

impl WindowManager {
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
}
