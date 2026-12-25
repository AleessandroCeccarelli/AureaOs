// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Drives the Wayland connection from the application's calloop loop.
//!
//! The socket's descriptor is registered as a level-triggered readable source
//! purely to wake the loop. Reading and dispatching happen right after each
//! loop iteration, so handlers always run with `&mut TerminalWindow` and no
//! source callback needs to own the event queue.

use std::io::ErrorKind;

use calloop::{Interest, LoopHandle, Mode, PostAction, generic::Generic};
use wayland_client::{Connection, EventQueue, backend::WaylandError};

use super::state::TerminalWindow;

pub struct ConnectionPump {
    connection: Connection,
    queue: EventQueue<TerminalWindow>,
}

impl ConnectionPump {
    pub fn new(connection: Connection, queue: EventQueue<TerminalWindow>) -> Self {
        Self { connection, queue }
    }

    /// Wake the event loop whenever the compositor sent something.
    pub fn watch(
        &self,
        handle: &LoopHandle<'static, TerminalWindow>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let descriptor = self.connection.backend().poll_fd().try_clone_to_owned()?;
        handle
            .insert_source(
                Generic::new(descriptor, Interest::READ, Mode::Level),
                |_, _, _| Ok(PostAction::Continue),
            )
            .map_err(|error| format!("wayland source: {error}"))?;
        Ok(())
    }

    /// Run handlers for events that are already queued.
    pub fn dispatch_pending(
        &mut self,
        app: &mut TerminalWindow,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.queue.dispatch_pending(app)?;
        self.flush()
    }

    /// Read what the socket holds (without blocking), then run handlers.
    pub fn pump(&mut self, app: &mut TerminalWindow) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(guard) = self.queue.prepare_read() {
            match guard.read() {
                Ok(_) => {}
                // Nothing to read, or interrupted by a signal: retry next turn.
                Err(WaylandError::Io(error))
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
                Err(error) => return Err(error.into()),
            }
        }
        self.dispatch_pending(app)
    }

    /// Send queued requests; a full socket is retried on the next iteration.
    pub fn flush(&self) -> Result<(), Box<dyn std::error::Error>> {
        match self.connection.flush() {
            Ok(()) => Ok(()),
            Err(WaylandError::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) =>
            {
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }
}
