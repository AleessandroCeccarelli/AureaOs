// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The seat, pointer and keyboard objects each client has bound.

use std::collections::HashMap;

use wayland_server::{
    Resource,
    protocol::{wl_keyboard::WlKeyboard, wl_pointer::WlPointer, wl_seat::WlSeat},
};

use crate::WaylandClientId;

#[derive(Debug, Default)]
pub struct SeatBinds {
    seats: Vec<WlSeat>,
    pointers: HashMap<WaylandClientId, Vec<WlPointer>>,
    keyboards: HashMap<WaylandClientId, Vec<WlKeyboard>>,
}

impl SeatBinds {
    pub fn add_seat(&mut self, seat: WlSeat) {
        self.seats.push(seat);
    }

    pub fn add_pointer(&mut self, client: WaylandClientId, pointer: WlPointer) {
        self.pointers.entry(client).or_default().push(pointer);
    }

    pub fn add_keyboard(&mut self, client: WaylandClientId, keyboard: WlKeyboard) {
        self.keyboards.entry(client).or_default().push(keyboard);
    }

    pub fn seats(&mut self) -> Vec<WlSeat> {
        self.seats.retain(Resource::is_alive);
        self.seats.clone()
    }

    pub fn pointers_of(&mut self, client: &WaylandClientId) -> Vec<WlPointer> {
        let list = self.pointers.entry(client.clone()).or_default();
        list.retain(Resource::is_alive);
        list.clone()
    }

    pub fn keyboards_of(&mut self, client: &WaylandClientId) -> Vec<WlKeyboard> {
        let list = self.keyboards.entry(client.clone()).or_default();
        list.retain(Resource::is_alive);
        list.clone()
    }

    pub fn all_keyboards(&mut self) -> Vec<WlKeyboard> {
        let mut all = Vec::new();
        for list in self.keyboards.values_mut() {
            list.retain(Resource::is_alive);
            all.extend(list.iter().cloned());
        }
        all
    }

    pub fn forget_client(&mut self, client: &WaylandClientId) {
        self.pointers.remove(client);
        self.keyboards.remove(client);
    }
}
