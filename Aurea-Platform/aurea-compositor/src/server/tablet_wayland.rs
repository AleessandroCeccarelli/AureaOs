// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned Wayland tablet-v2 manager and client-scoped seat resources.
//!
//! This module deliberately does not depend on Smithay's tablet manager.
//! Registration is kept explicit so the compositor can switch the advertised
//! global only when the complete tablet/tool/pad event path is ready.

use wayland_protocols::wp::tablet::zv2::server::{
    zwp_tablet_manager_v2::{Request as TabletManagerRequest, ZwpTabletManagerV2},
    zwp_tablet_seat_v2::{Request as TabletSeatRequest, ZwpTabletSeatV2},
};
use wayland_server::{
    backend::ClientId, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
};

/// Protocol dispatch implementation kept separate from compositor state.
pub(crate) struct TabletWaylandProtocol;

/// Advertise the standard tablet-v2 manager at protocol version 1.
///
/// The caller must first remove the competing Smithay tablet-manager global
/// and delegate implementations; registering both would publish duplicate
/// globals with the same interface name.
pub(crate) fn register<D>(display: &DisplayHandle)
where
    D: GlobalDispatch<ZwpTabletManagerV2, (), D> + 'static,
{
    display.create_global::<D, ZwpTabletManagerV2, ()>(1, ());
}

impl<D> GlobalDispatch<ZwpTabletManagerV2, (), D> for TabletWaylandProtocol
where
    D: Dispatch<ZwpTabletManagerV2, ()> + 'static,
{
    fn bind(
        _state: &mut D,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<ZwpTabletManagerV2>,
        _global_data: &(),
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, ());
    }
}

impl<D> Dispatch<ZwpTabletManagerV2, (), D> for TabletWaylandProtocol
where
    D: Dispatch<ZwpTabletManagerV2, ()>
        + Dispatch<ZwpTabletSeatV2, ClientId>
        + 'static,
{
    fn request(
        _state: &mut D,
        client: &Client,
        resource: &ZwpTabletManagerV2,
        request: TabletManagerRequest,
        _data: &(),
        _display: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            TabletManagerRequest::GetTabletSeat { tablet_seat, seat } => {
                let belongs_to_client = seat
                    .client()
                    .is_some_and(|owner| owner.id() == client.id());

                if !belongs_to_client {
                    resource.post_error(0, "wl_seat belongs to a different client");
                    return;
                }

                // Keep the owning client on the child resource. This is the
                // isolation key for subsequent tablet/tool/pad publication.
                data_init.init(tablet_seat, client.id());
            }
            TabletManagerRequest::Destroy => {
                // Wayland destroys destructor-request resources after dispatch.
            }
            _ => {}
        }
    }
}

impl<D> Dispatch<ZwpTabletSeatV2, ClientId, D> for TabletWaylandProtocol
where
    D: 'static,
{
    fn request(
        _state: &mut D,
        _client: &Client,
        _resource: &ZwpTabletSeatV2,
        request: TabletSeatRequest,
        _data: &ClientId,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            TabletSeatRequest::Destroy => {
                // The resource's destructor request is finalized by Wayland.
            }
            _ => {}
        }
    }
}
