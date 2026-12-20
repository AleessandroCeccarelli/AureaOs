// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer protocol handler.

use smithay_client_toolkit::reexports::client::{Connection, QueueHandle, protocol::wl_pointer};
use smithay_client_toolkit::{
    delegate_pointer,
    seat::pointer::{PointerEvent, PointerEventKind, PointerHandler},
    shell::WaylandSurface,
};

use super::state::TerminalWindow;

impl PointerHandler for TerminalWindow {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            if &event.surface != self.window.wl_surface() {
                continue;
            }
            let (x, y) = event.position;
            match event.kind {
                PointerEventKind::Enter { serial } => {
                    self.link_cursor.entered(serial);
                    self.view.pointer_moved(x, y);
                }
                PointerEventKind::Motion { .. } => {
                    self.view.pointer_moved(x, y);
                }
                PointerEventKind::Leave { .. } => self.link_cursor.left(),
                PointerEventKind::Press {
                    time,
                    button,
                    serial,
                } => {
                    self.last_input_serial = Some(serial);
                    self.view.pointer_moved(x, y);
                    self.view.pointer_button(time, button, true);
                }
                PointerEventKind::Release {
                    time,
                    button,
                    serial,
                } => {
                    self.last_input_serial = Some(serial);
                    self.view.pointer_button(time, button, false);
                }
                PointerEventKind::Axis { vertical, .. } => {
                    self.view.pointer_axis(vertical.absolute, vertical.value120);
                }
            }
        }
        self.link_cursor.sync(self.view.pointer_over_link());
        self.redraw_if_needed();
    }
}

delegate_pointer!(TerminalWindow);
