// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! XDG wm_base resource ownership and positioner factory dispatch.
//!
//! The global is deliberately not published by this module yet. Requests other
//! than create_positioner remain unavailable until their protocol domains exist.

use wayland_protocols::xdg::shell::server::{
    xdg_wm_base::{self, XdgWmBase},
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch,
};

use crate::client_access::WaylandClientId;

use super::positioner::PositionerObjectData;

/// Per-client state attached to one bound xdg_wm_base resource.
#[derive(Clone, Debug, Default)]
pub(super) struct WmBaseObjectData {
    client_id: WaylandClientId,
}

impl GlobalDispatch<XdgWmBase, ()> for crate::core::WaylandCoreState {
    fn bind(
        _state: &mut Self,
        _display: &DisplayHandle,
        client: &Client,
        resource: wayland_server::New<XdgWmBase>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(
            resource,
            WmBaseObjectData {
                client_id: WaylandClientId::from_client(client),
            },
        );
    }
}

impl Dispatch<XdgWmBase, WmBaseObjectData> for crate::core::WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _resource: &XdgWmBase,
        request: xdg_wm_base::Request,
        data: &WmBaseObjectData,
        _display: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            xdg_wm_base::Request::CreatePositioner { id } => {
                data_init.init(
                    id,
                    PositionerObjectData::new(data.client_id.clone()),
                );
            }
            // These requests are intentionally not activated before their
            // corresponding protocol state and lifecycle handlers exist.
            xdg_wm_base::Request::Destroy
            | xdg_wm_base::Request::GetXdgSurface { .. }
            | xdg_wm_base::Request::Pong { .. } => {}
            _ => {}
        }
    }
}
