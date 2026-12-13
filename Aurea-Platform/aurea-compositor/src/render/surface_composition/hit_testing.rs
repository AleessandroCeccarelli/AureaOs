// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland surface hit testing and toplevel lookup.

use smithay::desktop::{PopupManager, WindowSurfaceType, utils::under_from_surface_tree};

use super::super::*;

impl<'a> RenderScene<'a> {
    /// subsurface stacking. The returned origin is in global logical coordinates.
    pub fn surface_under(
        &self,
        point: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<i32, Logical>, &'a ToplevelSurface)> {
        for toplevel in self.toplevels.iter().rev() {
            let root = toplevel.surface.wl_surface();
            let popups = PopupManager::popups_for_surface(root).collect::<Vec<_>>();

            // Smithay yields nested children before their parents; preserve that
            // order here so the deepest/topmost popup wins hit testing.
            for (popup, popup_offset) in popups {
                let popup_origin = toplevel.location + popup_offset - popup.geometry().loc;
                if let Some((surface, location)) = under_from_surface_tree(
                    popup.wl_surface(),
                    point,
                    popup_origin,
                    WindowSurfaceType::POPUP | WindowSurfaceType::SUBSURFACE,
                ) {
                    return Some((surface, location, toplevel.surface));
                }
            }

            if let Some((surface, location)) = under_from_surface_tree(
                root,
                point,
                toplevel.location,
                WindowSurfaceType::TOPLEVEL | WindowSurfaceType::SUBSURFACE,
            ) {
                return Some((surface, location, toplevel.surface));
            }
        }

        None
    }

    /// Returns the topmost toplevel containing a client surface at this point.
    pub fn toplevel_under(&self, point: Point<f64, Logical>) -> Option<&'a ToplevelSurface> {
        self.surface_under(point).map(|(_, _, toplevel)| toplevel)
    }

    /// Imports mapped toplevel surface trees as Smithay render elements.
    ///
    /// Window and output positions are stored in logical coordinates. Elements
    /// are positioned relative to the output origin and converted to physical
}
