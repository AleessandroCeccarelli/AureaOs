// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Wayland display and listening-socket ownership.

use std::{
    collections::HashSet,
    io,
    os::fd::{AsFd, OwnedFd},
    sync::Arc,
};

use wayland_server::{Display, DisplayHandle, ListeningSocket};

use crate::validate_socket_name;

use super::client_access::{ClientDisconnectQueue, PublicClientData, WaylandClientId};

/// Owns the Wayland protocol display and its client listening socket.
///
/// This type owns protocol transport only. Compositor policy, globals,
/// surfaces, windows and rendering remain with their AureaOS domain owners.
pub struct WaylandServer<State: 'static> {
    display: Display<State>,
    listening_socket: ListeningSocket,
    disconnects: ClientDisconnectQueue,
    active_clients: HashSet<WaylandClientId>,
}

impl<State: 'static> WaylandServer<State> {
    /// Creates a server bound to a validated socket name in XDG_RUNTIME_DIR.
    pub fn bind(socket_name: &str) -> io::Result<Self> {
        validate_socket_name(socket_name)?;
        let listening_socket = ListeningSocket::bind(socket_name).map_err(io::Error::other)?;
        Self::with_socket(listening_socket)
    }

    /// Creates a server using the first available AureaOS Wayland socket name.
    pub fn bind_auto(basename: &str, range: impl IntoIterator<Item = usize>) -> io::Result<Self> {
        validate_socket_name(basename)?;
        let listening_socket =
            ListeningSocket::bind_auto(basename, range).map_err(io::Error::other)?;
        Self::with_socket(listening_socket)
    }

    fn with_socket(listening_socket: ListeningSocket) -> io::Result<Self> {
        let display = Display::new().map_err(io::Error::other)?;
        Ok(Self {
            display,
            listening_socket,
            disconnects: ClientDisconnectQueue::default(),
            active_clients: HashSet::new(),
        })
    }

    /// Returns a handle used to create globals and interact with protocol state.
    pub fn display_handle(&self) -> DisplayHandle {
        self.display.handle()
    }

    /// Returns the bound socket basename when the socket was created by name.
    pub fn socket_name(&self) -> Option<&std::ffi::OsStr> {
        self.listening_socket.socket_name()
    }

    /// Returns a duplicated descriptor for registering client connections
    /// with the compositor-owned event loop.
    pub fn listener_poll_fd(&self) -> io::Result<OwnedFd> {
        self.listening_socket.as_fd().try_clone_to_owned()
    }

    /// Returns a duplicated descriptor for registering Wayland client traffic
    /// with the compositor-owned event loop.
    pub fn display_poll_fd(&self) -> io::Result<OwnedFd> {
        self.display.as_fd().try_clone_to_owned()
    }

    /// Accepts every connection currently queued by the listening socket.
    /// The caller invokes this only after the listener descriptor is readable.
    pub fn accept_pending(&mut self) -> io::Result<usize> {
        let mut accepted = 0;
        let mut display_handle: DisplayHandle = self.display.handle();
        while let Some(stream) = self.listening_socket.accept()? {
            if self.active_clients.len() >= crate::MAX_WAYLAND_CLIENTS {
                drop(stream);
                continue;
            }
            let client = display_handle.insert_client(
                stream,
                Arc::new(PublicClientData::new(self.disconnects.clone())),
            )?;
            self.active_clients
                .insert(WaylandClientId::from_backend(client.id()));
            accepted += 1;
        }
        Ok(accepted)
    }

    /// Returns and clears client disconnect notifications collected by the
    /// Wayland backend. The compositor must reconcile these identities on its
    /// owner thread before discarding protocol-to-window associations.
    pub fn drain_disconnected_clients(&mut self) -> Vec<WaylandClientId> {
        let disconnected = self.disconnects.drain();
        for client in &disconnected {
            self.active_clients.remove(client);
        }
        disconnected
    }

    /// Dispatches all currently pending client protocol requests.
    /// The caller invokes this only after the display descriptor is readable.
    pub fn dispatch_clients(&mut self, state: &mut State) -> io::Result<usize>
    where
        State: crate::WaylandClientLifecycle,
    {
        let dispatched = self.display.dispatch_clients(state)?;
        for client in self.drain_disconnected_clients() {
            state.reconcile_wayland_client_disconnect(&client);
        }
        Ok(dispatched)
    }

    /// Flushes pending protocol events to connected clients.
    pub fn flush_clients(&mut self) -> io::Result<()> {
        self.display.flush_clients()
    }
}
