// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hand cursor over a link and resize cursors on the window border, through
//! the standard `wp_cursor_shape_v1` protocol. A compositor that does not
//! offer it leaves the cursor alone.

use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, globals::GlobalList, protocol::wl_pointer::WlPointer,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};

use super::state::TerminalWindow;
use crate::chrome::ResizeEdge;
use crate::view::PointerCursor;

fn shape_of(cursor: PointerCursor) -> Shape {
    match cursor {
        PointerCursor::Default => Shape::Default,
        PointerCursor::Link => Shape::Pointer,
        PointerCursor::Resize(edge) => match edge {
            ResizeEdge::Top => Shape::NResize,
            ResizeEdge::Bottom => Shape::SResize,
            ResizeEdge::Left => Shape::WResize,
            ResizeEdge::Right => Shape::EResize,
            ResizeEdge::TopLeft => Shape::NwResize,
            ResizeEdge::TopRight => Shape::NeResize,
            ResizeEdge::BottomLeft => Shape::SwResize,
            ResizeEdge::BottomRight => Shape::SeResize,
        },
    }
}

/// Tracks the shape the Terminal asked for, so each change is sent once.
#[derive(Default)]
pub struct CursorShape {
    manager: Option<WpCursorShapeManagerV1>,
    device: Option<WpCursorShapeDeviceV1>,
    enter_serial: Option<u32>,
    shown: Option<PointerCursor>,
}

impl CursorShape {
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
        self.shown = None;
    }

    /// The pointer entered the window; shapes may be set against this serial.
    pub fn entered(&mut self, serial: u32) {
        self.enter_serial = Some(serial);
        // The compositor resets the cursor on enter.
        self.shown = None;
    }

    pub fn left(&mut self) {
        self.enter_serial = None;
        self.shown = None;
    }

    /// Show `cursor` when it differs from the one already requested.
    pub fn sync(&mut self, cursor: PointerCursor) {
        let current = self.shown.unwrap_or(PointerCursor::Default);
        if cursor == current {
            return;
        }
        let (Some(device), Some(serial)) = (&self.device, self.enter_serial) else {
            return;
        };
        device.set_shape(serial, shape_of(cursor));
        self.shown = Some(cursor);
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
