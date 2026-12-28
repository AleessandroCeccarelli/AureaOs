// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Binds and requests of `xdg_activation_v1` and `xdg_activation_token_v1`.

use wayland_protocols::xdg::activation::v1::server::{
    xdg_activation_token_v1::{self, XdgActivationTokenV1},
    xdg_activation_v1::{self, XdgActivationV1},
};
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource};

use crate::{WaylandClientId, WaylandSurfaceId, core::WaylandCoreState};

use super::pending::ActivationTokenObjectData;

impl GlobalDispatch<XdgActivationV1, ()> for WaylandCoreState {
    fn bind(
        _state: &mut Self,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<XdgActivationV1>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(resource, ());
    }
}

impl Dispatch<XdgActivationV1, ()> for WaylandCoreState {
    fn request(
        state: &mut Self,
        _client: &Client,
        _resource: &XdgActivationV1,
        request: xdg_activation_v1::Request,
        _data: &(),
        _display: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            xdg_activation_v1::Request::GetActivationToken { id } => {
                data_init.init(id, ActivationTokenObjectData::default());
            }
            xdg_activation_v1::Request::Activate { token, surface } => {
                state
                    .activation
                    .redeem(&token, WaylandSurfaceId::from_resource(&surface));
            }
            _ => {}
        }
    }
}

impl Dispatch<XdgActivationTokenV1, ActivationTokenObjectData> for WaylandCoreState {
    fn request(
        state: &mut Self,
        client: &Client,
        resource: &XdgActivationTokenV1,
        request: xdg_activation_token_v1::Request,
        data: &ActivationTokenObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        use xdg_activation_token_v1::Request;
        let already_used = |resource: &XdgActivationTokenV1| {
            resource.post_error(
                xdg_activation_token_v1::Error::AlreadyUsed as u32,
                "the token was already committed",
            );
        };
        match request {
            Request::SetSerial { serial, .. } => {
                if data.with(|p| p.committed) {
                    return already_used(resource);
                }
                data.with(|p| p.serial = Some(serial));
            }
            Request::SetAppId { app_id } => {
                if data.with(|p| p.committed) {
                    return already_used(resource);
                }
                data.with(|p| p.app_id = Some(app_id));
            }
            Request::SetSurface { surface } => {
                if data.with(|p| p.committed) {
                    return already_used(resource);
                }
                let id = WaylandSurfaceId::from_resource(&surface);
                data.with(|p| p.surface = Some(id));
            }
            Request::Commit => {
                if data.with(|p| std::mem::replace(&mut p.committed, true)) {
                    return already_used(resource);
                }
                let (serial, app_id, surface) =
                    data.with(|p| (p.serial, p.app_id.take(), p.surface.take()));
                let client_id = WaylandClientId::from_client(client);
                // A token that could not be issued is announced as an empty
                // string, which never matches anything when redeemed.
                let token = state
                    .activation
                    .issue_for_client(&client_id, serial, app_id, surface)
                    .unwrap_or_default();
                resource.done(token);
            }
            _ => {}
        }
    }
}
