// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owner-thread assembly of the Wayland transport and compositor event loop.

use std::{
    cell::RefCell,
    io,
    rc::Rc,
    time::Duration,
};

use aurea_wayland::{WaylandCoreState, WaylandServer};

use crate::{
    event_loop::CompositorEventLoop,
    wayland::WaylandEventSources,
};

/// Owns the initial Wayland server runtime on its compositor thread.
///
/// This is a transport/runtime foundation only. It does not implement
/// surfaces with buffer ownership, input, window policy, rendering or KMS.
pub struct WaylandCompositorService {
    event_loop: CompositorEventLoop<WaylandCoreState>,
    server: Rc<RefCell<WaylandServer<WaylandCoreState>>>,
    state: WaylandCoreState,
    event_sources: Option<WaylandEventSources>,
}

impl WaylandCompositorService {
    /// Binds the requested Wayland socket and installs the core global.
    pub fn bind(socket_name: &str) -> io::Result<Self> {
        let server = Rc::new(RefCell::new(WaylandServer::bind(socket_name)?));
        let mut state = WaylandCoreState::default();

        {
            let server_ref = server
                .try_borrow()
                .map_err(|_| io::Error::other("Wayland server is already borrowed"))?;
            state.initialize(&server_ref.display_handle());
        }

        let event_loop = CompositorEventLoop::new()
            .map_err(|error| io::Error::other(format!("unable to create compositor event loop: {error}")))?;
        let event_sources = WaylandEventSources::register(&event_loop.handle(), Rc::clone(&server))?;

        Ok(Self {
            event_loop,
            server,
            state,
            event_sources: Some(event_sources),
        })
    }

    /// Returns the bound Wayland socket name, when available.
    pub fn socket_name(&self) -> Option<String> {
        self.server
            .try_borrow()
            .ok()
            .and_then(|server| server.socket_name().map(|name| name.to_string_lossy().into_owned()))
    }

    /// Dispatches the single compositor loop until the supplied shutdown
    /// predicate becomes true. Registered sources are always removed before
    /// this method returns, including when dispatch reports an I/O error.
    pub fn run_until(
        &mut self,
        mut shutdown_requested: impl FnMut() -> bool,
    ) -> io::Result<()> {
        if self.event_sources.is_none() {
            return Err(io::Error::other(
                "compositor service event sources have already been unregistered",
            ));
        }

        let dispatch_result = loop {
            if shutdown_requested() {
                break Ok(());
            }

            if let Err(error) = self.event_loop.dispatch(
                Duration::from_millis(50),
                &mut self.state,
            ) {
                break Err(io::Error::other(format!(
                    "compositor event-loop dispatch failed: {error}"
                )));
            }
        };

        if let Some(event_sources) = self.event_sources.take() {
            event_sources.unregister(&self.event_loop.handle());
        }

        dispatch_result
    }
}
