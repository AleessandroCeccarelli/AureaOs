// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hand cursor over a link, through the standard `wp_cursor_shape_v1`
//! protocol. A compositor that does not offer it leaves the cursor alone.

use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, globals::GlobalList, protocol::wl_pointer::WlPointer,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};

use super::state::TerminalWindow;

/// Tracks the shape the Terminal asked for, so each change is sent once.
#[derive(Default)]
pub struct LinkCursor {
    manager: Option<WpCursorShapeManagerV1>,
    device: Option<WpCursorShapeDeviceV1>,
    enter_serial: Option<u32>,
    showing_hand: bool,
}

impl LinkCursor {
    pub fn bind(globals: &GlobalList, qh: &QueueHandle<TerminalWindow>) -> Self {
        Self {
            manager: globals.bind(qh, 1..=1, ()).ok(),
            ..Self::default()
        }
    }

    pub fn attach(&mut self, pointer: &WlPointer, qh: &QueueHandle<TerminalWindow>) {
        self.device = self
            .manager
            .as_ref()
            .map(|manager| manager.get_pointer(pointer, qh, ()));
    }

    pub fn detach(&mut self) {
        if let Some(device) = self.device.take() {
            device.destroy();
        }
        self.enter_serial = None;
        self.showing_hand = false;
    }

    /// The pointer entered the window; shapes may be set against this serial.
    pub fn entered(&mut self, serial: u32) {
        self.enter_serial = Some(serial);
        // The compositor resets the cursor on enter.
        self.showing_hand = false;
    }

    pub fn left(&mut self) {
        self.enter_serial = None;
        self.showing_hand = false;
    }

    /// Switch between the hand and the normal cursor when `over_link` changes.
    pub fn sync(&mut self, over_link: bool) {
        if over_link == self.showing_hand {
            return;
        }
        let (Some(device), Some(serial)) = (&self.device, self.enter_serial) else {
            return;
        };
        device.set_shape(
            serial,
            if over_link {
                Shape::Pointer
            } else {
                Shape::Default
            },
        );
        self.showing_hand = over_link;
    }
}

impl Dispatch<WpCursorShapeManagerV1, ()> for TerminalWindow {
    fn event(
        _: &mut Self,
        _: &WpCursorShapeManagerV1,
        _: <WpCursorShapeManagerV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpCursorShapeDeviceV1, ()> for TerminalWindow {
    fn event(
        _: &mut Self,
        _: &WpCursorShapeDeviceV1,
        _: <WpCursorShapeDeviceV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
