// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

//! Cursor shapes through the standard `wp_cursor_shape_v1` protocol. A
//! compositor that does not offer it leaves the cursor alone.

use aurea_app_window::{App, Cursor, ResizeEdge};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, globals::GlobalList, protocol::wl_pointer::WlPointer,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};

use crate::host::Host;

fn shape_of(cursor: Cursor) -> Shape {
    match cursor {
        Cursor::Default => Shape::Default,
        Cursor::Pointer => Shape::Pointer,
        Cursor::Text => Shape::Text,
        Cursor::Grab => Shape::Grab,
        Cursor::Grabbing => Shape::Grabbing,
        Cursor::Crosshair => Shape::Crosshair,
        Cursor::NotAllowed => Shape::NotAllowed,
        Cursor::Resize(edge) => match edge {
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

/// Tracks the shape the application asked for, so each change is sent once.
#[derive(Default)]
pub struct CursorShape {
    manager: Option<WpCursorShapeManagerV1>,
    device: Option<WpCursorShapeDeviceV1>,
    enter_serial: Option<u32>,
    wanted: Cursor,
    shown: Option<Cursor>,
}

impl CursorShape {
    pub fn bind<A: App + 'static>(globals: &GlobalList, qh: &QueueHandle<Host<A>>) -> Self {
        Self {
            manager: globals.bind(qh, 1..=1, ()).ok(),
            ..Self::default()
        }
    }

    pub fn attach<A: App + 'static>(&mut self, pointer: &WlPointer, qh: &QueueHandle<Host<A>>) {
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
        self.sync();
    }

    pub fn left(&mut self) {
        self.enter_serial = None;
        self.shown = None;
    }

    /// Remembers the shape the application wants and shows it when it can.
    pub fn want(&mut self, cursor: Cursor) {
        self.wanted = cursor;
        self.sync();
    }

    fn sync(&mut self) {
        let current = self.shown.unwrap_or(Cursor::Default);
        if self.wanted == current {
            return;
        }
        let (Some(device), Some(serial)) = (&self.device, self.enter_serial) else {
            return;
        };
        device.set_shape(serial, shape_of(self.wanted));
        self.shown = Some(self.wanted);
    }
}

macro_rules! ignore_events {
    ($($proxy:ty),* $(,)?) => {$(
        impl<A: App + 'static> Dispatch<$proxy, ()> for Host<A> {
            fn event(
                _: &mut Self,
                _: &$proxy,
                _: <$proxy as Proxy>::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        }
    )*};
}

ignore_events!(WpCursorShapeManagerV1, WpCursorShapeDeviceV1);
