// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates destruction cleanup across protocol resources and native policy.

use super::AureaCompositor;

impl AureaCompositor {
    /// Releases native window records and protocol mappings before the
    /// transitional protocol manager drops destroyed toplevel handles.
    pub(crate) fn prune_dead_window_protocols(&mut self) -> bool {
        let dead_surfaces = self.windowing.window_manager.dead_toplevel_surfaces();

        for surface in dead_surfaces {
            let Some(window_id) = self.window_protocols.unbind_surface(&surface) else {
                continue;
            };

            if self.windowing.native.window(window_id).is_some() {
                if let Err(error) = self.windowing.native.remove_window(window_id) {
                    tracing::warn!(?window_id, ?error, "Unable to remove destroyed native window");
                }
            } else if let Err(error) = self.windowing.native.cancel_window_reservation(window_id) {
                tracing::warn!(?window_id, ?error, "Unable to cancel abandoned native window identity");
            }
        }

        self.windowing.window_manager.remove_dead_toplevels()
    }
    /// Synchronizes a protocol-side geometry transition into the native
    /// window record. The protocol manager is still a temporary configure
    /// adapter; rendering and policy consume the native snapshot.
    pub(crate) fn synchronize_native_window_geometry(
        &mut self,
        surface: &wayland_server::protocol::wl_surface::WlSurface,
    ) -> bool {
        let Some(window_id) = self.window_protocols.id_for_surface(surface) else {
            return false;
        };
        let Some(geometry) = self
            .windowing
            .window_manager()
            .native_geometry_for_surface(surface)
        else {
            return false;
        };
        if self.windowing.native.window(window_id).is_none() {
            return false;
        }
        if self.windowing.native.window(window_id).is_some_and(|window| window.geometry == geometry) {
            return false;
        }
        match self.windowing.native.set_geometry(window_id, geometry) {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(?window_id, ?error, "Unable to synchronize native AureaOS window geometry");
                false
            }
        }
    }

}
