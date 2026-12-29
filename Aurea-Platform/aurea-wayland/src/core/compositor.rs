// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! wl_compositor resource data and request handling.

use std::sync::Arc;

use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, Resource,
    protocol::wl_compositor::{self, WlCompositor},
};

use crate::WaylandClientId;

use super::{
    region::RegionObjectData,
    surface::{SurfaceObjectData, WaylandSurfaceId},
};

/// Data attached to each client-bound wl_compositor object.
#[derive(Debug, Default)]
pub struct CompositorObjectData;

impl Dispatch<WlCompositor, CompositorObjectData> for super::WaylandCoreState {
    fn request(
        state: &mut Self,
        client: &Client,
        _resource: &WlCompositor,
        request: wl_compositor::Request,
        _data: &CompositorObjectData,
        _display: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_compositor::Request::CreateSurface { id } => {
                let surface = data_init.init(
                    id,
                    SurfaceObjectData::new(
                        WaylandClientId::from_client(client),
                        Arc::clone(&state.surface_damage_accounting),
                    ),
                );
                state.seat_runtime.surfaces.register(&surface);
                let surface_id = WaylandSurfaceId::from_resource(&surface);
                state
                    .surface_tree
                    .register_surface(surface_id.clone(), WaylandClientId::from_client(client));
                if let Some(data) = surface.data::<SurfaceObjectData>() {
                    state.surface_commits.register(
                        surface_id,
                        WaylandClientId::from_client(client),
                        data.commit_manager(),
                        data.commit_hook_slot(),
                    );
                }
            }
            wl_compositor::Request::CreateRegion { id } => {
                let owner = WaylandClientId::from_client(client);
                let reservation = state.region_accounting.reserve_region(owner.clone());
                let accepted = reservation.is_ok();
                data_init.init(
                    id,
                    RegionObjectData::new(
                        owner,
                        Arc::clone(&state.region_accounting),
                        reservation.ok(),
                    ),
                );
                if !accepted {
                    client.kill(
                        _display,
                        crate::display_error::no_memory("too many live wl_region resources"),
                    );
                }
            }
            wl_compositor::Request::Release => {}
            _ => {}
        }
    }
}
