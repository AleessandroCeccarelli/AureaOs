// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! wl_surface resource data and its currently supported request handling.

use std::{cell::RefCell, rc::Rc};

use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle,
    protocol::wl_surface::{self, WlSurface},
};

/// Data attached to each client-created wl_surface.
#[derive(Clone, Debug, Default)]
pub struct SurfaceObjectData {
    state: Rc<RefCell<SurfaceProtocolState>>,
}

impl SurfaceObjectData {
    /// Returns a snapshot of the protocol-level surface state.
    pub fn snapshot(&self) -> SurfaceProtocolState {
        self.state.borrow().clone()
    }
}

/// Protocol state retained for a wl_surface object.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurfaceProtocolState {
    /// Number of commit requests received by this surface.
    pub commit_count: u64,
    /// Whether the client has requested destruction of this object.
    pub destroy_requested: bool,
}

impl Dispatch<WlSurface, SurfaceObjectData> for super::WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _resource: &WlSurface,
        request: wl_surface::Request,
        data: &SurfaceObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_surface::Request::Commit => {
                let mut state = data.state.borrow_mut();
                state.commit_count = state.commit_count.saturating_add(1);
            }
            wl_surface::Request::Destroy => {
                data.state.borrow_mut().destroy_requested = true;
            }
            _ => {}
        }
    }
}
