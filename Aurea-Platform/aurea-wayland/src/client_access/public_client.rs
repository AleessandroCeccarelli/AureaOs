// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Client data assigned to connections accepted by the public Wayland socket.

use wayland_server::backend::{ClientData, ClientId, DisconnectReason};

use super::lifecycle::ClientDisconnectQueue;

/// Data assigned to clients accepted from the public Wayland listening socket.
#[derive(Debug)]
pub(crate) struct PublicClientData {
    disconnects: ClientDisconnectQueue,
}

impl PublicClientData {
    pub(crate) fn new(disconnects: ClientDisconnectQueue) -> Self {
        Self { disconnects }
    }
}

impl ClientData for PublicClientData {
    fn disconnected(&self, client_id: ClientId, _reason: DisconnectReason) {
        self.disconnects.record(client_id);
    }
}
