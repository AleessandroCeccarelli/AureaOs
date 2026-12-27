// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Process-pinned identity ownership for live Wayland connections.

use std::collections::HashMap;

use aurea_desktop_api::application::UnixPeerCredentials;
use aurea_security::{LinuxProcessIdentityResolver, ResolvedWaylandPeer};
use aurea_wayland::{WaylandClientId, WaylandPeerCredentials, MAX_WAYLAND_CLIENTS};

/// Owns verified process-instance pins keyed by exact Wayland connection IDs.
#[derive(Default)]
pub struct WaylandPeerIdentityManager {
    resolver: LinuxProcessIdentityResolver,
    peers: HashMap<WaylandClientId, ResolvedWaylandPeer>,
}

impl WaylandPeerIdentityManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolves transport credentials against procfs and retains each pidfd.
    /// Invalid or unverifiable peers are deliberately omitted.
    pub fn resolve(&mut self, pending: Vec<WaylandPeerCredentials>) {
        self.peers.retain(|_, peer| peer.ensure_process_alive().is_ok());

        for raw in pending {
            if self.peers.len() >= MAX_WAYLAND_CLIENTS
                || self.peers.contains_key(raw.client())
            {
                continue;
            }

            if let Ok(peer) = self.resolver.resolve_wayland_peer(
                raw.process_id(),
                raw.user_id(),
                raw.group_id(),
            ) {
                self.peers.insert(raw.client().clone(), peer);
            }
        }
    }

    /// Invalidates all process pins belonging to disconnected Wayland clients.
    pub fn remove_disconnected(&mut self, disconnected: Vec<WaylandClientId>) {
        for client in disconnected {
            self.peers.remove(&client);
        }
    }

    /// Returns a peer tuple only while its exact pinned process remains alive.
    pub fn peer_for(&self, client: &WaylandClientId) -> Option<UnixPeerCredentials> {
        let peer = self.peers.get(client)?;
        peer.ensure_process_alive().ok()?;
        Some(peer.peer_credentials())
    }

    pub fn len(&self) -> usize {
        self.peers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.peers.is_empty()
    }
}
