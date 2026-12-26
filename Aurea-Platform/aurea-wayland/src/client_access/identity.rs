// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Opaque identity for one live Wayland client connection.

use wayland_server::{Client, backend::ClientId};

/// Stable, server-assigned identity for a single Wayland client connection.
///
/// This wraps the backend's opaque ClientId. It is not a PID, UID, object
/// number or client-provided string. Equality is valid only for the lifetime
/// of the represented connection; disconnect invalidates the backend ID.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WaylandClientId(ClientId);

impl WaylandClientId {
    /// Captures the server-owned identity from a dispatch callback.
    pub(crate) fn from_client(client: &Client) -> Self {
        Self(client.id())
    }

    pub(super) fn from_backend(client_id: ClientId) -> Self {
        Self(client_id)
    }
}
