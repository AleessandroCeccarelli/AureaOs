// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Requests of `wl_seat`, `wl_pointer` and `wl_keyboard`.

use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
    protocol::{
        wl_keyboard::{self, WlKeyboard},
        wl_pointer::{self, WlPointer},
        wl_seat::{self, WlSeat},
    },
};

use crate::{WaylandClientId, core::WaylandCoreState};

use super::{AUREA_WL_SEAT_NAME, SeatObjectData, keyboard_events};

/// Object data of `wl_pointer`.
#[derive(Debug, Default)]
pub struct PointerObjectData;

/// Object data of `wl_keyboard`.
#[derive(Debug, Default)]
pub struct KeyboardObjectData;

impl GlobalDispatch<WlSeat, ()> for WaylandCoreState {
    fn bind(
        state: &mut Self,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<WlSeat>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        let seat = data_init.init(resource, SeatObjectData);
        seat.capabilities(state.seat_runtime.capabilities.to_protocol());
        if seat.version() >= 2 {
            seat.name(AUREA_WL_SEAT_NAME.to_owned());
        }
        state.seat_runtime.binds.add_seat(seat);
    }
}

impl Dispatch<WlSeat, SeatObjectData> for WaylandCoreState {
    fn request(
        state: &mut Self,
        client: &Client,
        resource: &WlSeat,
        request: wl_seat::Request,
        _data: &SeatObjectData,
        _display: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        let owner = WaylandClientId::from_client(client);
        match request {
            wl_seat::Request::GetPointer { id } => {
                let pointer = data_init.init(id, PointerObjectData);
                if !state.seat_runtime.capabilities.pointer {
                    resource.post_error(
                        wl_seat::Error::MissingCapability as u32,
                        "the seat has no pointer",
                    );
                    return;
                }
                state.seat_runtime.binds.add_pointer(owner, pointer);
            }
            wl_seat::Request::GetKeyboard { id } => {
                let keyboard = data_init.init(id, KeyboardObjectData);
                if !state.seat_runtime.capabilities.keyboard {
                    resource.post_error(
                        wl_seat::Error::MissingCapability as u32,
                        "the seat has no keyboard",
                    );
                    return;
                }
                if let Some(keymap) = state.seat_runtime.keymap.as_ref() {
                    keyboard_events::send_setup(&keyboard, keymap, state.seat_runtime.repeat);
                }
                state.seat_runtime.binds.add_keyboard(owner, keyboard);
            }
            wl_seat::Request::GetTouch { .. } => {
                resource.post_error(
                    wl_seat::Error::MissingCapability as u32,
                    "the seat has no touch device",
                );
            }
            _ => {}
        }
    }
}

impl Dispatch<WlPointer, PointerObjectData> for WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _resource: &WlPointer,
        request: wl_pointer::Request,
        _data: &PointerObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        // `set_cursor` is accepted and not acted on: the compositor draws its
        // own cursor until client cursor surfaces are supported. `release`
        // is a destructor.
        let _ = request;
    }
}

impl Dispatch<WlKeyboard, KeyboardObjectData> for WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _resource: &WlKeyboard,
        request: wl_keyboard::Request,
        _data: &KeyboardObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        // `release` is the only request and a destructor.
        let _ = request;
    }
}
