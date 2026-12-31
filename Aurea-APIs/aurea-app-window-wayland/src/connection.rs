// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

//! Drives the Wayland connection from the application's calloop loop.
//!
//! The socket's descriptor is registered as a level-triggered readable source
//! purely to wake the loop. Reading and dispatching happen right after each
//! loop iteration, so handlers always run with `&mut Host` and no source
//! callback needs to own the event queue.

use std::io::ErrorKind;

use aurea_app_window::App;
use calloop::{Interest, LoopHandle, Mode, PostAction, generic::Generic};
use wayland_client::{Connection, EventQueue, backend::WaylandError};

use crate::{error::RunError, host::Host};

pub struct ConnectionPump<A: App + 'static> {
    connection: Connection,
    queue: EventQueue<Host<A>>,
}

impl<A: App + 'static> ConnectionPump<A> {
    pub fn new(connection: Connection, queue: EventQueue<Host<A>>) -> Self {
        Self { connection, queue }
    }

    /// Wakes the event loop whenever the compositor sent something.
    pub fn watch(&self, handle: &LoopHandle<'static, Host<A>>) -> Result<(), RunError> {
        let descriptor = self
            .connection
            .backend()
            .poll_fd()
            .try_clone_to_owned()
            .map_err(|error| RunError::new("socket", error))?;
        handle
            .insert_source(
                Generic::new(descriptor, Interest::READ, Mode::Level),
                |_, _, _| Ok(PostAction::Continue),
            )
            .map_err(|error| RunError::new("wayland source", error))?;
        Ok(())
    }

    /// Runs handlers for events that are already queued.
    pub fn dispatch_pending(&mut self, host: &mut Host<A>) -> Result<(), RunError> {
        self.queue
            .dispatch_pending(host)
            .map_err(|error| RunError::new("dispatch", error))?;
        self.flush()
    }

    /// Reads what the socket holds (without blocking), then runs handlers.
    pub fn pump(&mut self, host: &mut Host<A>) -> Result<(), RunError> {
        if let Some(guard) = self.queue.prepare_read() {
            match guard.read() {
                Ok(_) => {}
                // Nothing to read, or interrupted by a signal: next turn.
                Err(WaylandError::Io(error))
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
                Err(error) => return Err(RunError::new("read", error)),
            }
        }
        self.dispatch_pending(host)
    }

    /// Sends queued requests; a full socket is retried on the next turn.
    fn flush(&self) -> Result<(), RunError> {
        match self.connection.flush() {
            Ok(()) => Ok(()),
            Err(WaylandError::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) =>
            {
                Ok(())
            }
            Err(error) => Err(RunError::new("flush", error)),
        }
    }
}
