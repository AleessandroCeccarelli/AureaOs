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


use std::collections::HashMap;
use wayland_server::{DisplayHandle, Resource};

/// Raw transport credentials for one server-assigned Wayland connection.
/// These values are attribution inputs, never authenticated identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaylandPeerCredentials {
    client: WaylandClientId,
    process_id: u32,
    user_id: u32,
    group_id: u32,
}

impl WaylandPeerCredentials {
    fn capture(client: &Client, display: &DisplayHandle) -> Option<Self> {
        let credentials = client.get_credentials(display).ok()?;
        let process_id = u32::try_from(credentials.pid).ok().filter(|pid| *pid != 0)?;
        Some(Self {
            client: WaylandClientId::from_client(client),
            process_id,
            user_id: credentials.uid,
            group_id: credentials.gid,
        })
    }

    pub fn client(&self) -> &WaylandClientId { &self.client }
    pub fn process_id(&self) -> u32 { self.process_id }
    pub fn user_id(&self) -> u32 { self.user_id }
    pub fn group_id(&self) -> u32 { self.group_id }
}

#[derive(Debug, Default)]
pub(crate) struct WaylandPeerCredentialsRegistry {
    entries: HashMap<WaylandClientId, WaylandPeerCredentials>,
}

impl WaylandPeerCredentialsRegistry {
    pub(crate) fn capture(&mut self, client: &Client, display: &DisplayHandle) {
        let Some(credentials) = WaylandPeerCredentials::capture(client, display) else { return };
        if self.entries.len() >= crate::MAX_WAYLAND_CLIENTS
            || self.entries.contains_key(credentials.client())
        {
            return;
        }
        self.entries.insert(credentials.client.clone(), credentials);
    }

    pub(crate) fn remove(&mut self, client: &WaylandClientId) {
        self.entries.remove(client);
    }

    pub(crate) fn drain(&mut self) -> Vec<WaylandPeerCredentials> {
        self.entries.drain().map(|(_, value)| value).collect()
    }
}
