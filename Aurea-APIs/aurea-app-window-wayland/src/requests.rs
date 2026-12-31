// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

//! Carries out what the application asked for.

use aurea_app_window::{App, Request};

use crate::host::Host;

impl<A: App + 'static> Host<A> {
    pub fn apply(&mut self, requests: Vec<Request>) {
        for request in requests {
            match request {
                Request::Close => self.exit = true,
                Request::Minimize => self.window.set_minimized(),
                Request::ToggleMaximize => {
                    self.window.set_maximized(!self.window.state.maximized);
                }
                Request::SetFullscreen(fullscreen) => self.window.set_fullscreen(fullscreen),
                Request::BeginMove => {
                    if let (Some(seat), Some(serial)) = (&self.seat, self.last_input_serial) {
                        self.window.start_move(&seat.seat, serial);
                    }
                }
                Request::BeginResize(edge) => {
                    if let (Some(seat), Some(serial)) = (&self.seat, self.last_input_serial) {
                        self.window.start_resize(&seat.seat, serial, edge);
                    }
                }
                Request::SetTitle(title) => self.window.set_title(title),
                Request::SetCursor(cursor) => self.cursor.want(cursor),
                // Painting is decided by `needs_paint`; the application only
                // has to have marked itself changed.
                Request::Redraw => self.frame_pending = false,
            }
        }
    }
}
