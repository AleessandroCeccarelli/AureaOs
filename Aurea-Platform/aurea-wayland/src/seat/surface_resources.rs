// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The live `wl_surface` resources, looked up by identity.

use std::collections::HashMap;

use wayland_server::{Resource, protocol::wl_surface::WlSurface};

use crate::WaylandSurfaceId;

/// Input events must name a surface object, but the compositor only knows
/// surface identities. This keeps the resource for each live surface.
#[derive(Debug, Default)]
pub struct SurfaceResources {
    surfaces: HashMap<WaylandSurfaceId, WlSurface>,
}

impl SurfaceResources {
    pub fn register(&mut self, surface: &WlSurface) {
        self.surfaces
            .insert(WaylandSurfaceId::from_resource(surface), surface.clone());
    }

    pub fn remove(&mut self, id: &WaylandSurfaceId) {
        self.surfaces.remove(id);
    }

    /// Drops the entries of surfaces whose client is gone.
    pub fn prune_dead(&mut self) {
        self.surfaces.retain(|_, surface| surface.is_alive());
    }

    /// The resource for `id`, if the surface is still alive.
    pub fn live(&self, id: &WaylandSurfaceId) -> Option<WlSurface> {
        self.surfaces
            .get(id)
            .filter(|surface| surface.is_alive())
            .cloned()
    }
}
