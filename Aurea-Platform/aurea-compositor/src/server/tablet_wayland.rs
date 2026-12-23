// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Staged AureaOS tablet-v2 dispatch logic.
//!
//! The dispatch implementation is parameterized over the eventual compositor
//! state so it can be wired in during the protocol cutover. It is intentionally
//! not delegated to AureaCompositor yet: Smithay currently owns the live
//! tablet-v2 Dispatch implementations, and registering both would conflict.

use wayland_protocols::wp::tablet::zv2::server::{
    zwp_tablet_manager_v2::{Request as TabletManagerRequest, ZwpTabletManagerV2},
    zwp_tablet_seat_v2::{Request as TabletSeatRequest, ZwpTabletSeatV2},
};
use wayland_server::{
    backend::ClientId, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
};

/// AureaOS tablet-v2 dispatch implementation, awaiting the atomic cutover.
pub(crate) struct TabletWaylandProtocol;

impl<D> GlobalDispatch<ZwpTabletManagerV2, (), D> for TabletWaylandProtocol
where
    D: Dispatch<ZwpTabletManagerV2, ()> + Dispatch<ZwpTabletSeatV2, ClientId> + 'static,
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
    D: Dispatch<ZwpTabletManagerV2, ()> + Dispatch<ZwpTabletSeatV2, ClientId> + 'static,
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

                // ClientId scopes every child resource created for this seat.
                data_init.init(tablet_seat, client.id());
            }
            TabletManagerRequest::Destroy => {}
            _ => {}
        }
    }
}

impl<D> Dispatch<ZwpTabletSeatV2, ClientId, D> for TabletWaylandProtocol {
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
            TabletSeatRequest::Destroy => {}
            _ => {}
        }
    }
}
