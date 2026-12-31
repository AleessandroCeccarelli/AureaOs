// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::{Cursor, ResizeEdge};

/// What an application can ask of the window. The back end carries these
/// out after the call that produced them returns.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Close,
    Minimize,
    ToggleMaximize,
    SetFullscreen(bool),
    /// Start dragging the window; only valid right after a button press.
    BeginMove,
    /// Start resizing from an edge; only valid right after a button press.
    BeginResize(ResizeEdge),
    SetTitle(String),
    SetCursor(Cursor),
    /// Paint again at the next opportunity.
    Redraw,
}

/// Collects the requests an application makes during one call.
#[derive(Debug, Default)]
pub struct Context {
    requests: Vec<Request>,
}

impl Context {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn request(&mut self, request: Request) {
        self.requests.push(request);
    }

    pub fn close(&mut self) {
        self.request(Request::Close);
    }

    pub fn minimize(&mut self) {
        self.request(Request::Minimize);
    }

    pub fn toggle_maximize(&mut self) {
        self.request(Request::ToggleMaximize);
    }

    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        self.request(Request::SetFullscreen(fullscreen));
    }

    pub fn begin_move(&mut self) {
        self.request(Request::BeginMove);
    }

    pub fn begin_resize(&mut self, edge: ResizeEdge) {
        self.request(Request::BeginResize(edge));
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.request(Request::SetTitle(title.into()));
    }

    pub fn set_cursor(&mut self, cursor: Cursor) {
        self.request(Request::SetCursor(cursor));
    }

    pub fn redraw(&mut self) {
        self.request(Request::Redraw);
    }

    /// The requests made so far, oldest first; the context is empty after.
    pub fn take(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.requests)
    }
}
