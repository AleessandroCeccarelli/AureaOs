// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Core Wayland seat protocol publication.
//!
//! Device capabilities are supplied by the Input integration boundary. This
//! module never advertises a capability until its event path is connected.

use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch,
    protocol::wl_seat::{self, WlSeat},
};

/// Highest wl_seat version currently implemented by this adapter.
///
/// Version 5 includes the release request. Newer protocol additions are not
/// advertised until their semantics are implemented.
pub const AUREA_WL_SEAT_VERSION: u32 = 5;

/// Stable name for AureaOS's initial logical input seat.
pub const AUREA_WL_SEAT_NAME: &str = "aurea-seat-0";

/// Object data for a client-bound wl_seat resource.
#[derive(Debug, Default)]
pub struct SeatObjectData;

/// Installs the public wl_seat global exactly once.
pub fn initialize_seat_global<State>(
    state: &mut SeatProtocolState,
    display: &DisplayHandle,
) where
    State: 'static,
{
    if state.global_created {
        return;
    }

    display.create_global::<SeatProtocolState, WlSeat, _>(AUREA_WL_SEAT_VERSION, ());
    state.global_created = true;
}

/// Protocol-owned publication state for the logical seat.
#[derive(Debug, Default)]
pub struct SeatProtocolState {
    global_created: bool,
}

impl SeatProtocolState {
    pub fn is_initialized(&self) -> bool {
        self.global_created
    }
}

impl GlobalDispatch<WlSeat, ()> for SeatProtocolState {
    fn bind(
        _state: &mut Self,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: wayland_server::New<WlSeat>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        let seat = data_init.init(resource, SeatObjectData);
        seat.name(AUREA_WL_SEAT_NAME.to_owned());
        seat.capabilities(wl_seat::Capability::empty());
    }
}

impl Dispatch<WlSeat, SeatObjectData> for SeatProtocolState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        resource: &WlSeat,
        request: wl_seat::Request,
        _data: &SeatObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_seat::Request::GetPointer { .. }
            | wl_seat::Request::GetKeyboard { .. }
            | wl_seat::Request::GetTouch { .. } => {
                resource.post_error(
                    wl_seat::Error::MissingCapability,
                    "requested input capability is not currently available",
                );
            }
            wl_seat::Request::Release => {}
            _ => {}
        }
    }
}
