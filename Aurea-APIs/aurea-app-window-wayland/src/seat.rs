// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

//! The seat: hands out the keyboard and the pointer as capabilities come
//! and go.

use aurea_app_window::App;
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    protocol::wl_seat::{self, Capability, WlSeat},
};

use crate::{host::Host, keyboard::KeyboardInput, pointer::PointerInput};

pub struct SeatBinding {
    pub name: u32,
    pub seat: WlSeat,
}

impl<A: App + 'static> Host<A> {
    fn seat_capabilities(&mut self, capabilities: Capability, qh: &QueueHandle<Self>) {
        let Some(seat) = self.seat.as_ref().map(|binding| binding.seat.clone()) else {
            return;
        };
        let has_keyboard = capabilities.contains(Capability::Keyboard);
        if has_keyboard && self.keyboard.is_none() {
            self.keyboard = Some(KeyboardInput::new(seat.get_keyboard(qh, ())));
        } else if !has_keyboard {
            self.drop_keyboard();
        }
        let has_pointer = capabilities.contains(Capability::Pointer);
        if has_pointer && self.pointer.is_none() {
            let device = seat.get_pointer(qh, ());
            self.cursor.attach(&device, qh);
            self.pointer = Some(PointerInput::new(device));
        } else if !has_pointer {
            self.drop_pointer();
        }
    }

    fn drop_keyboard(&mut self) {
        if let Some(mut keyboard) = self.keyboard.take() {
            keyboard.repeat.stop(&self.loop_handle);
            keyboard.release();
        }
    }

    fn drop_pointer(&mut self) {
        if let Some(pointer) = self.pointer.take() {
            self.cursor.detach();
            pointer.release();
        }
    }

    /// The seat went away: everything bound to it goes with it.
    pub(crate) fn seat_removed(&mut self) {
        self.drop_keyboard();
        self.drop_pointer();
        if let Some(drag_drop) = self.drag_drop.as_mut() {
            drag_drop.detach_seat();
        }
        self.drops = Default::default();
        if let Some(binding) = self.seat.take()
            && binding.seat.version() >= 5
        {
            binding.seat.release();
        }
        self.last_input_serial = None;
    }
}

impl<A: App + 'static> Dispatch<WlSeat, ()> for Host<A> {
    fn event(
        state: &mut Self,
        _: &WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        {
            state.seat_capabilities(capabilities, qh);
        }
    }
}
