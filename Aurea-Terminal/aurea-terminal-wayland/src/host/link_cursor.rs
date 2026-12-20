// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hand cursor over a link, through the standard `wp_cursor_shape_v1`
//! protocol. A compositor that does not offer it leaves the cursor alone.

use smithay_client_toolkit::globals::GlobalData;
use smithay_client_toolkit::reexports::client::globals::GlobalList;
use smithay_client_toolkit::reexports::client::protocol::wl_pointer::WlPointer;
use smithay_client_toolkit::reexports::client::{Dispatch, QueueHandle};
use smithay_client_toolkit::reexports::protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};
use smithay_client_toolkit::seat::pointer::cursor_shape::CursorShapeManager;

/// Tracks the shape the Terminal asked for, so each change is sent once.
#[derive(Default)]
pub struct LinkCursor {
    manager: Option<CursorShapeManager>,
    device: Option<WpCursorShapeDeviceV1>,
    enter_serial: Option<u32>,
    showing_hand: bool,
}

impl LinkCursor {
    pub fn bind<State>(globals: &GlobalList, qh: &QueueHandle<State>) -> Self
    where
        State: Dispatch<WpCursorShapeManagerV1, GlobalData> + 'static,
    {
        Self {
            manager: CursorShapeManager::bind(globals, qh).ok(),
            ..Self::default()
        }
    }

    pub fn attach<State>(&mut self, pointer: &WlPointer, qh: &QueueHandle<State>)
    where
        State: Dispatch<WpCursorShapeDeviceV1, GlobalData> + 'static,
    {
        self.device = self
            .manager
            .as_ref()
            .map(|manager| manager.get_shape_device(pointer, qh));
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
