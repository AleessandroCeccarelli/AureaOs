// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! wl_region request dispatch.

use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle,
    protocol::wl_region::{self, WlRegion},
};

use super::RegionObjectData;

impl Dispatch<WlRegion, RegionObjectData> for super::super::WaylandCoreState {
    fn request(
        _state: &mut Self,
        client: &Client,
        resource: &WlRegion,
        request: wl_region::Request,
        data: &RegionObjectData,
        display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        let manager = data.manager();
        let mut manager = manager
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let accepted = match request {
            wl_region::Request::Add {
                x,
                y,
                width,
                height,
            } => manager.add(x, y, width, height),
            wl_region::Request::Subtract {
                x,
                y,
                width,
                height,
            } => manager.subtract(x, y, width, height),
            wl_region::Request::Destroy => true,
            _ => true,
        };

        if !accepted {
            drop(manager);
            client.kill(
                display,
                crate::display_error::no_memory(
                    "AureaOS wl_region operation limit exceeded",
                ),
            );
        }

        let _ = resource;
    }
}
