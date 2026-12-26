// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! wl_surface resource identity and protocol-owned request state.

use std::sync::{Arc, Mutex};

use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, Resource,
    backend::ObjectId,
    protocol::wl_surface::{self, WlSurface},
};

use crate::WaylandClientId;

/// Opaque identity for one exact Wayland surface resource.
///
/// The backend ObjectId includes the owning client and protocol-object
/// generation. It remains safe against numeric Wayland object-ID reuse.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WaylandSurfaceId(ObjectId);

impl WaylandSurfaceId {
    /// Captures the backend identity of a live wl_surface resource.
    pub fn from_resource(surface: &WlSurface) -> Self {
        Self(surface.id())
    }
}

/// Data attached to each client-created wl_surface.
#[derive(Clone, Debug)]
pub struct SurfaceObjectData {
    client_id: WaylandClientId,
    state: Arc<Mutex<SurfaceProtocolState>>,
}

impl SurfaceObjectData {
    pub(crate) fn new(client_id: WaylandClientId) -> Self {
        Self {
            client_id,
            state: Arc::new(Mutex::new(SurfaceProtocolState::default())),
        }
    }

    /// Returns the server-assigned owner identity for this surface.
    pub fn client_id(&self) -> &WaylandClientId {
        &self.client_id
    }

    /// Returns a snapshot of the protocol-level surface state.
    pub fn snapshot(&self) -> SurfaceProtocolState {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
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
                let mut state = data
                    .state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                state.commit_count = state.commit_count.saturating_add(1);
            }
            wl_surface::Request::Destroy => {
                data.state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .destroy_requested = true;
            }
            _ => {}
        }
    }
}
