// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Startup and shutdown capabilities for the compositor owner thread.

use std::{io, os::unix::net::UnixStream, sync::mpsc};

use aurea_desktop_api::ShutdownSignal;

/// Capabilities granted to the compositor worker entry point.
///
/// The context contains only lifecycle synchronization. It deliberately does
/// not carry domain controllers, service managers or compositor constructor
/// options. The worker creates and owns its runtime on the receiving thread.
pub(super) struct CompositorWorkerContext {
    shutdown: ShutdownSignal,
    ready_sender: Option<mpsc::SyncSender<()>>,
    trusted_connection_sender: Option<mpsc::SyncSender<Option<UnixStream>>>,
    start_receiver: mpsc::Receiver<()>,
}

impl CompositorWorkerContext {
    pub(super) fn new(
        shutdown: ShutdownSignal,
        ready_sender: mpsc::SyncSender<()>,
        trusted_connection_sender: mpsc::SyncSender<Option<UnixStream>>,
        start_receiver: mpsc::Receiver<()>,
    ) -> Self {
        Self {
            shutdown,
            ready_sender: Some(ready_sender),
            trusted_connection_sender: Some(trusted_connection_sender),
            start_receiver,
        }
    }

    /// Publishes an optional private input-method capability, then readiness.
    ///
    /// The capability is transferred before readiness so the Shell cannot
    /// proceed while the one-shot handoff is incomplete.
    pub(super) fn signal_ready(
        &mut self,
        trusted_connection: Option<UnixStream>,
    ) -> io::Result<()> {
        let trusted_sender = self
            .trusted_connection_sender
            .take()
            .ok_or_else(|| io::Error::other("compositor readiness was already signalled"))?;
        let ready_sender = self
            .ready_sender
            .take()
            .ok_or_else(|| io::Error::other("compositor readiness was already signalled"))?;

        trusted_sender
            .send(trusted_connection)
            .map_err(|_| io::Error::other("Shell input-method receiver was dropped"))?;
        ready_sender
            .send(())
            .map_err(|_| io::Error::other("Shell startup was cancelled"))
    }

    /// Waits until Shell has started its runtime and released the worker.
    ///
    /// A disconnected start gate means startup was cancelled; the caller
    /// should return without entering its dispatch loop.
    pub(super) fn wait_for_start(&self) -> bool {
        self.start_receiver.recv().is_ok() && !self.shutdown_requested()
    }

    /// Returns whether Shell has requested compositor shutdown.
    pub(super) fn shutdown_requested(&self) -> bool {
        self.shutdown.is_shutdown_requested()
    }

    /// Borrows the legacy shutdown signal while the current service adapter
    /// is being migrated. New runtime entry points should use
    /// shutdown_requested instead.
    pub(super) fn legacy_shutdown_signal(&self) -> &ShutdownSignal {
        &self.shutdown
    }
}
