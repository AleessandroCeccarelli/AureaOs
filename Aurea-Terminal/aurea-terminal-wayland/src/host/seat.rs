// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Seat capabilities: keyboard with key repeat, and pointer.

use smithay_client_toolkit::reexports::client::{Connection, QueueHandle, protocol::wl_seat};
use smithay_client_toolkit::{
    delegate_seat,
    seat::{Capability, SeatHandler, SeatState},
};

use super::state::TerminalWindow;

impl SeatHandler for TerminalWindow {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        if let Some(clipboard) = self.clipboard.as_mut() {
            clipboard.attach_seat(qh, &seat);
        }
    }

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            let repeat = Box::new(|state: &mut TerminalWindow, _: &_, event| {
                state.handle_key(event);
            });
            if let Ok(keyboard) = self.seat_state.get_keyboard_with_repeat(
                qh,
                &seat,
                None,
                self.loop_handle.clone(),
                repeat,
            ) {
                self.keyboard = Some(keyboard);
            }
        }
        if capability == Capability::Pointer
            && self.pointer.is_none()
            && let Ok(pointer) = self.seat_state.get_pointer(qh, &seat)
        {
            self.link_cursor.attach(&pointer, qh);
            self.pointer = Some(pointer);
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard
            && let Some(keyboard) = self.keyboard.take()
        {
            keyboard.release();
        }
        if capability == Capability::Pointer
            && let Some(pointer) = self.pointer.take()
        {
            self.link_cursor.detach();
            pointer.release();
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {
        if let Some(clipboard) = self.clipboard.as_mut() {
            clipboard.detach_seat();
        }
        self.last_input_serial = None;
        self.view.cancel_wayland_paste_request();
    }
}

delegate_seat!(TerminalWindow);
