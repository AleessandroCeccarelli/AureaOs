// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! A server and a client in one thread, joined by a socket pair.

use std::{os::unix::net::UnixStream, sync::Arc};

use aurea_wayland::{WaylandCoreState, WaylandSurfaceId};
use wayland_client::backend as wayland_backend;
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
    protocol::{wl_compositor::WlCompositor, wl_registry::WlRegistry, wl_surface::WlSurface},
};
use wayland_server::{Display, backend::ClientData};

use crate::client::Client;

struct NoData;
impl ClientData for NoData {}

pub struct Harness {
    pub display: Display<WaylandCoreState>,
    pub state: WaylandCoreState,
    pub queue: EventQueue<Client>,
    pub qh: QueueHandle<Client>,
    pub client: Client,
    pub conn: Connection,
    pub server_client: wayland_server::Client,
    pub registry: WlRegistry,
}

impl Harness {
    pub fn new() -> Self {
        let display = Display::<WaylandCoreState>::new().unwrap();
        let mut state = WaylandCoreState::default();
        state.initialize(&display.handle());

        let (server_side, client_side) = UnixStream::pair().unwrap();
        client_side.set_nonblocking(true).unwrap();
        let server_client = display
            .handle()
            .insert_client(server_side, Arc::new(NoData))
            .unwrap();
        let conn = Connection::from_socket(client_side).unwrap();
        let queue = conn.new_event_queue();
        let qh = queue.handle();
        let registry = conn.display().get_registry(&qh, ());

        let mut harness = Self {
            display,
            state,
            queue,
            qh,
            client: Client::default(),
            conn,
            server_client,
            registry,
        };
        harness.pump();
        harness
    }

    /// Moves messages both ways until nothing is left in flight.
    pub fn pump(&mut self) {
        for _ in 0..6 {
            self.queue.dispatch_pending(&mut self.client).unwrap();
            self.conn.flush().unwrap();
            self.display.dispatch_clients(&mut self.state).unwrap();
            self.display.flush_clients().unwrap();
            if let Some(guard) = self.conn.prepare_read() {
                let _ = guard.read();
            }
            self.queue.dispatch_pending(&mut self.client).unwrap();
        }
    }

    /// Like `pump`, for a test that expects the server to end the connection
    /// with a protocol error; returns that error.
    pub fn pump_expecting_error(&mut self) -> Option<wayland_backend::protocol::ProtocolError> {
        for _ in 0..6 {
            let _ = self.queue.dispatch_pending(&mut self.client);
            let _ = self.conn.flush();
            let _ = self.display.dispatch_clients(&mut self.state);
            let _ = self.display.flush_clients();
            if let Some(guard) = self.conn.prepare_read() {
                let _ = guard.read();
            }
            let _ = self.queue.dispatch_pending(&mut self.client);
        }
        self.conn.protocol_error()
    }

    /// Binds the first global of interface `I`, at most at `version`.
    pub fn bind<I>(&mut self, version: u32) -> I
    where
        I: Proxy + 'static,
        Client: Dispatch<I, ()>,
    {
        let name = I::interface().name;
        let (global, _, offered) = self
            .client
            .registry_globals
            .iter()
            .find(|(_, interface, _)| interface == name)
            .cloned()
            .unwrap_or_else(|| panic!("the server did not offer {name}"));
        let bound = self
            .registry
            .bind::<I, _, _>(global, version.min(offered), &self.qh, ());
        self.pump();
        bound
    }

    /// A new client surface and the server's identity for it.
    pub fn surface(&mut self) -> (WlSurface, WaylandSurfaceId) {
        let compositor: WlCompositor = self.bind(4);
        let surface = compositor.create_surface(&self.qh, ());
        self.pump();
        let resource = self
            .server_client
            .object_from_protocol_id::<wayland_server::protocol::wl_surface::WlSurface>(
                &self.display.handle(),
                surface.id().protocol_id(),
            )
            .unwrap();
        (surface, WaylandSurfaceId::from_resource(&resource))
    }
}
