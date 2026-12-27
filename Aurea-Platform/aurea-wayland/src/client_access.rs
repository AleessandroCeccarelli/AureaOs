// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Server-assigned identity and lifecycle for Wayland client connections.

mod identity;
mod lifecycle;
mod peer_credentials;
mod public_client;

pub use identity::WaylandClientId;
pub use peer_credentials::WaylandPeerCredentials;
pub(crate) use peer_credentials::WaylandPeerCredentialsRegistry;

/// Lifecycle hook invoked after the Wayland backend reports a disconnect.
pub trait WaylandClientLifecycle {
    /// Removes state associated with the exact disconnected connection.
    fn reconcile_wayland_client_disconnect(&mut self, client: &WaylandClientId);
}

pub(crate) use lifecycle::ClientDisconnectQueue;
pub(crate) use public_client::PublicClientData;
