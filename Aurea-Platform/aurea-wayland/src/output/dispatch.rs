// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Binds and requests of `wl_output`, `zxdg_output_manager_v1` and `zxdg_output_v1`.

use wayland_protocols::xdg::xdg_output::zv1::server::{
    zxdg_output_manager_v1::{self, ZxdgOutputManagerV1},
    zxdg_output_v1::{self, ZxdgOutputV1},
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
    protocol::wl_output::{self, WlOutput},
};

use crate::core::WaylandCoreState;

use super::{description::WaylandOutputId, wl_events::send_description, xdg_events::send_logical};

impl GlobalDispatch<WlOutput, WaylandOutputId> for WaylandCoreState {
    fn bind(
        state: &mut Self,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<WlOutput>,
        id: &WaylandOutputId,
        data_init: &mut DataInit<'_, Self>,
    ) {
        let resource = data_init.init(resource, *id);
        // The global can only disappear between a bind and this call if the
        // compositor removed it; an unknown output is announced empty.
        if let Some(output) = state.outputs.description(*id) {
            send_description(&resource, output, true);
        }
        state.outputs.record_wl(*id, resource);
    }
}

impl Dispatch<WlOutput, WaylandOutputId> for WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _resource: &WlOutput,
        request: wl_output::Request,
        _id: &WaylandOutputId,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        // `release` is the only request and a destructor: nothing to do.
        let _ = request;
    }
}

impl GlobalDispatch<ZxdgOutputManagerV1, ()> for WaylandCoreState {
    fn bind(
        _state: &mut Self,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<ZxdgOutputManagerV1>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(resource, ());
    }
}

impl Dispatch<ZxdgOutputManagerV1, ()> for WaylandCoreState {
    fn request(
        state: &mut Self,
        _client: &Client,
        _resource: &ZxdgOutputManagerV1,
        request: zxdg_output_manager_v1::Request,
        _data: &(),
        _display: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        if let zxdg_output_manager_v1::Request::GetXdgOutput { id, output } = request {
            let output_id = output.data::<WaylandOutputId>().copied();
            match output_id {
                Some(output_id) => {
                    let resource = data_init.init(id, output_id);
                    if let Some(description) = state.outputs.description(output_id) {
                        send_logical(&resource, description, true);
                    }
                    state.outputs.record_xdg(output_id, resource);
                }
                None => {
                    // A wl_output of another compositor object: give the
                    // client an inert object rather than killing it.
                    data_init.init(id, WaylandOutputId(u64::MAX));
                }
            }
        }
    }
}

impl Dispatch<ZxdgOutputV1, WaylandOutputId> for WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _resource: &ZxdgOutputV1,
        request: zxdg_output_v1::Request,
        _id: &WaylandOutputId,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        // `destroy` is the only request: nothing to do.
        let _ = request;
    }
}
