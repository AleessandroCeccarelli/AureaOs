// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! One in-flight drag and the destination currently under the pointer.

use wayland_server::protocol::{
    wl_data_offer::WlDataOffer, wl_data_source::WlDataSource, wl_surface::WlSurface,
};

use crate::{WaylandClientId, WaylandSurfaceId};

#[derive(Debug)]
pub(crate) struct DragSession {
    pub source: Option<WlDataSource>,
    pub owner: WaylandClientId,
    pub origin: WaylandSurfaceId,
    /// Optional client-provided drag icon. The renderer-facing bridge can
    /// snapshot this surface without coupling it to data transfer state.
    pub icon: Option<WlSurface>,
    pub target: Option<DragTarget>,
}

impl DragSession {
    pub fn new(
        source: Option<WlDataSource>,
        owner: WaylandClientId,
        origin: WaylandSurfaceId,
        icon: Option<WlSurface>,
    ) -> Self {
        Self {
            source,
            owner,
            origin,
            icon,
            target: None,
        }
    }
}

#[derive(Debug)]
pub(crate) struct DragTarget {
    pub owner: WaylandClientId,
    pub surface: WlSurface,
    pub offer: Option<WlDataOffer>,
}
