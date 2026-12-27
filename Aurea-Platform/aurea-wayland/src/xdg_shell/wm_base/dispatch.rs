// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland request dispatch for one client-bound xdg_wm_base resource.

use wayland_protocols::xdg::shell::server::xdg_wm_base::{
    self, XdgWmBase,
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, Resource,
};

use crate::client_access::WaylandClientId;

use super::WmBaseObjectData;
use crate::xdg_shell::{
    positioner::PositionerObjectData,
    surface::{claim_surface, SurfaceClaimError, XdgSurfaceObjectData},
};

impl GlobalDispatch<XdgWmBase, ()> for crate::core::WaylandCoreState {
    fn bind(
        _state: &mut Self,
        _display: &DisplayHandle,
        client: &Client,
        resource: wayland_server::New<XdgWmBase>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(resource, WmBaseObjectData::new(WaylandClientId::from_client(client)));
    }
}

impl Dispatch<XdgWmBase, WmBaseObjectData> for crate::core::WaylandCoreState {
    fn request(
        _state: &mut Self,
        client: &Client,
        resource: &XdgWmBase,
        request: xdg_wm_base::Request,
        data: &WmBaseObjectData,
        _display: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        if data.client_id != WaylandClientId::from_client(client) {
            resource.post_error(
                xdg_wm_base::Error::InvalidSurfaceState as u32,
                "xdg_wm_base request client identity mismatch",
            );
            return;
        }

        match request {
            xdg_wm_base::Request::CreatePositioner { id } => {
                data_init.init(id, PositionerObjectData::new(data.client_id.clone()));
            }
            xdg_wm_base::Request::Pong { serial } => {
                // Unknown and duplicate pongs are ignored; only a matching
                // outstanding ping changes liveness state.
                data.pings.acknowledge_pong(serial);
            }
            xdg_wm_base::Request::Destroy => {
                if data.children.has_live_surfaces() {
                    resource.post_error(
                        xdg_wm_base::Error::DefunctSurfaces as u32,
                        "xdg_wm_base destroyed while child xdg_surfaces are alive",
                    );
                    return;
                }
                resource.destroy();
            }
            xdg_wm_base::Request::GetXdgSurface { id, surface } => {
                let (surface_data, surface_id) = match claim_surface(client, &surface) {
                    Ok(claim) => claim,
                    Err(SurfaceClaimError::AlreadyAssociatedOrRoleAssigned) => {
                        resource.post_error(
                            xdg_wm_base::Error::Role,
                            "wl_surface already has an XDG association or another role",
                        );
                        return;
                    }
                    Err(
                        SurfaceClaimError::MissingSurfaceData
                        | SurfaceClaimError::ClientMismatch,
                    ) => {
                        resource.post_error(
                            xdg_wm_base::Error::InvalidSurfaceState,
                            "wl_surface is not owned by the requesting Wayland client",
                        );
                        return;
                    }
                };

                let lease = data.register_surface_child();
                data_init.init(
                    id,
                    XdgSurfaceObjectData::new(
                        data.client_id.clone(),
                        surface_data,
                        surface_id,
                        lease,
                    ),
                );
            }
            _ => {}
        }
    }
}
