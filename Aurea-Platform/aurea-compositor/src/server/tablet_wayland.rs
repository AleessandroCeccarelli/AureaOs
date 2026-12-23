// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned Wayland tablet-v2 manager and client-scoped seat resources.
//!
//! This module deliberately does not depend on Smithay's tablet manager.
//! Its global is registered only when the complete tablet/tool/pad event path
//! is ready and the competing Smithay global has been removed.

use wayland_protocols::wp::tablet::zv2::server::{
    zwp_tablet_manager_v2::{Request as TabletManagerRequest, ZwpTabletManagerV2},
    zwp_tablet_seat_v2::{Request as TabletSeatRequest, ZwpTabletSeatV2},
};
use wayland_server::{
    backend::ClientId, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
};

use crate::AureaCompositor;

/// Advertise the standard tablet-v2 manager at protocol version 1.
///
/// Do not call while Smithay's tablet-manager global is still registered.
pub(crate) fn register(display: &DisplayHandle) {
    display.create_global::<AureaCompositor, ZwpTabletManagerV2, ()>(1, ());
}

impl GlobalDispatch<ZwpTabletManagerV2, (), AureaCompositor> for AureaCompositor {
    fn bind(
        _state: &mut AureaCompositor,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<ZwpTabletManagerV2>,
        _global_data: &(),
        data_init: &mut DataInit<'_, AureaCompositor>,
    ) {
        data_init.init(resource, ());
    }
}

impl Dispatch<ZwpTabletManagerV2, (), AureaCompositor> for AureaCompositor {
    fn request(
        _state: &mut AureaCompositor,
        client: &Client,
        resource: &ZwpTabletManagerV2,
        request: TabletManagerRequest,
        _data: &(),
        _display: &DisplayHandle,
        data_init: &mut DataInit<'_, AureaCompositor>,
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

impl Dispatch<ZwpTabletSeatV2, ClientId, AureaCompositor> for AureaCompositor {
    fn request(
        _state: &mut AureaCompositor,
        _client: &Client,
        _resource: &ZwpTabletSeatV2,
        request: TabletSeatRequest,
        _data: &ClientId,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, AureaCompositor>,
    ) {
        match request {
            TabletSeatRequest::Destroy => {}
            _ => {}
        }
    }
}
