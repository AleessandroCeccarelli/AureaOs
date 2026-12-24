// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! geometry operations for the compositor window manager.

use super::*;

impl WindowManager {
    pub fn set_toplevel_location(&mut self, surface: &WlSurface, location: (i32, i32)) -> bool {
        self.remove_dead_toplevels();

        let Some(toplevel) = self
            .toplevels
            .iter_mut()
            .find(|toplevel| toplevel.surface.wl_surface() == surface)
        else {
            return false;
        };

        toplevel.location = Point::from(location);
        true
    }

    /// Atomically updates a managed toplevel's logical origin and requested size.
    ///
    /// The location is committed to compositor state before the bounded XDG
    /// configure is sent, so hit testing and rendering observe one coherent
    /// geometry transition. The client remains responsible for committing a
    /// buffer at the configured dimensions.
    pub fn set_toplevel_geometry(
        &mut self,
        surface: &WlSurface,
        location: (i32, i32),
        requested_size: (i32, i32),
        restore_size: (i32, i32),
    ) -> bool {
        self.remove_dead_toplevels();

        let targets = self.geometry_targets_for_surface(surface);
        let (width, height) = Self::bounded_window_size(requested_size);
        let mut updated = false;
        for target in targets {
            if let Some(toplevel) = self
                .toplevels
                .iter_mut()
                .find(|toplevel| toplevel.surface.wl_surface() == &target)
            {
                toplevel.location = Point::from(location);
                // An explicit geometry placement (including Snap) supersedes
                // any previously saved maximized geometry.
                toplevel.restore_geometry = None;
                toplevel.vertical_restore_geometry = None;
                toplevel.surface.with_pending_state(|state| {
                    state.size = Some(Size::from((width, height)));
                    state.states.unset(
                        smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State::Maximized,
                    );
                });
                toplevel.surface.send_configure();
                updated = true;
            }
        }
        updated
    }

    /// Requests a bounded logical size for a managed toplevel.
    ///
    /// The size is sent through the XDG configure handshake; clients remain
    /// responsible for committing a buffer at the configured dimensions.
    /// Returns false when the surface is not managed or has been destroyed.
    pub fn resize_toplevel(&mut self, surface: &WlSurface, requested: (i32, i32)) -> bool {
        self.remove_dead_toplevels();

        let Some(toplevel) = self
            .toplevels
            .iter()
            .find(|toplevel| toplevel.surface.wl_surface() == surface)
        else {
            return false;
        };

        let (width, height) = Self::bounded_window_size(requested);
        toplevel.surface.with_pending_state(|state| {
            state.size = Some(Size::from((width, height)));
        });
        toplevel.surface.send_configure();
        true
    }

    /// Clamps client-independent size requests to the compositor's supported range.
    pub fn bounded_window_size(requested: (i32, i32)) -> (i32, i32) {
        (
            requested
                .0
                .clamp(Self::MIN_WINDOW_WIDTH, Self::MAX_WINDOW_WIDTH),
            requested
                .1
                .clamp(Self::MIN_WINDOW_HEIGHT, Self::MAX_WINDOW_HEIGHT),
        )
    }

    /// Updates mapping state when a toplevel's buffer changes.
    pub fn update_surface_buffer(
        &mut self,
        surface: &WlSurface,
        mapped: Option<bool>,
    ) -> Option<bool> {
        self.remove_dead_toplevels();

        if let Some(mapped) = mapped
            && let Some(toplevel) = self
                .toplevels
                .iter_mut()
                .find(|toplevel| toplevel.surface.wl_surface() == surface)
        {
            // A buffer replacement on an already mapped surface is not a
            // mapping transition. Returning None avoids reapplying focus on
            // every subsequent content update.
            if toplevel.mapped == mapped {
                return None;
            }

            toplevel.mapped = mapped;
            return Some(mapped);
        }

        None
    }


    /// Saves the current geometry and applies a vertical-only maximize configure.
    pub fn maximize_toplevel_vertically(
        &mut self,
        surface: &WlSurface,
        location: (i32, i32),
        requested_size: (i32, i32),
        restore_size: (i32, i32),
    ) -> bool {
        self.remove_dead_toplevels();
        let (width, height) = Self::bounded_window_size(requested_size);
        let Some(toplevel) = self.toplevels.iter_mut()
            .find(|window| window.surface.wl_surface() == surface)
        else { return false; };
        if toplevel.vertical_restore_geometry.is_some() {
            return true;
        }
        toplevel.vertical_restore_geometry = Some((
            toplevel.location,
            Size::from(Self::bounded_window_size(restore_size)),
        ));
        toplevel.location = Point::from(location);
        toplevel.surface.with_pending_state(|state| {
            state.size = Some(Size::from((width, height)));
        });
        toplevel.surface.send_configure();
        true
    }

    /// Restores the exact location and size saved by vertical maximize.
    pub fn restore_toplevel_vertical_geometry(&mut self, surface: &WlSurface) -> bool {
        self.remove_dead_toplevels();
        let Some(toplevel) = self.toplevels.iter_mut()
            .find(|window| window.surface.wl_surface() == surface)
        else { return false; };
        let Some((location, size)) = toplevel.vertical_restore_geometry.take() else {
            return false;
        };
        toplevel.location = location;
        toplevel.surface.with_pending_state(|state| {
            state.size = Some(size);
        });
        toplevel.surface.send_configure();
        true
    }
}
