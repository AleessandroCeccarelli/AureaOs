// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Startup and shutdown capabilities for the compositor owner thread.

use std::{
    io,
    sync::{atomic::Ordering, mpsc},
};

use aurea_desktop_api::ShutdownSignal;

use super::worker_protocol::{RecoveryCommand, RecoveryTicket, WorkerEndpoint, WorkerReport};

/// Capabilities granted to the compositor worker entry point.
///
/// The context contains only lifecycle synchronization. It deliberately does
/// not carry domain controllers, service managers or compositor constructor
/// options. The worker creates and owns its runtime on the receiving thread.
pub struct CompositorWorkerContext {
    shutdown: ShutdownSignal,
    ready_sender: Option<mpsc::SyncSender<String>>,
    start_receiver: mpsc::Receiver<()>,
    protocol: WorkerEndpoint,
}

impl CompositorWorkerContext {
    pub(super) fn new(
        shutdown: ShutdownSignal,
        ready_sender: mpsc::SyncSender<String>,
        start_receiver: mpsc::Receiver<()>,
        protocol: WorkerEndpoint,
    ) -> Self {
        Self {
            shutdown,
            ready_sender: Some(ready_sender),
            start_receiver,
            protocol,
        }
    }

    /// Publishes readiness after owner-thread setup is complete.
    pub fn signal_ready(&mut self, display_name: String) -> io::Result<()> {
        let ready_sender = self
            .ready_sender
            .take()
            .ok_or_else(|| io::Error::other("compositor readiness was already signalled"))?;
        ready_sender
            .send(display_name)
            .map_err(|_| io::Error::other("Shell startup was cancelled"))
    }

    /// Waits until Shell has started its runtime and released the worker.
    ///
    /// A disconnected start gate means startup was cancelled; the caller
    /// should return without entering its dispatch loop.
    pub fn wait_for_start(&self) -> bool {
        self.start_receiver.recv().is_ok() && !self.shutdown_requested()
    }

    /// Returns whether Shell has requested compositor shutdown.
    pub fn shutdown_requested(&self) -> bool {
        self.shutdown.is_shutdown_requested()
    }

    /// Reports that teardown is blocked while retaining all owner-thread resources.
    pub fn report_teardown_blocked(
        &self,
        ticket: RecoveryTicket,
        diagnostic: impl AsRef<str>,
    ) -> io::Result<()> {
        self.protocol
            .reports
            .send(WorkerReport::blocked(ticket, diagnostic))
            .map_err(|_| io::Error::other("Shell recovery coordinator disconnected"))
    }

    /// Marks that this entry point has completed every owned-resource teardown.
    ///
    /// The worker wrapper publishes the terminal report only after the entry
    /// returns `Ok(())`, preventing a later error or panic from following an
    /// already-published success report.
    pub fn mark_teardown_complete(&self) {
        self.protocol
            .completion_reported
            .store(true, Ordering::Release);
    }

    /// Reports a terminal worker failure without implying resource release.
    pub fn report_failure(
        &self,
        ticket: Option<RecoveryTicket>,
        diagnostic: impl AsRef<str>,
    ) -> io::Result<()> {
        self.protocol
            .reports
            .send(WorkerReport::failed(ticket, diagnostic))
            .map_err(|_| io::Error::other("Shell recovery coordinator disconnected"))
    }

    /// Receives one explicit recovery command. This is intentionally not used
    /// until the Shell coordinator loop is connected.
    pub fn wait_for_recovery_command(&self) -> Option<RecoveryCommand> {
        self.protocol.commands.recv().ok()
    }

    /// Borrows the legacy shutdown signal while the current service adapter
    /// is being migrated. New runtime entry points should use
    /// shutdown_requested instead.
    pub(super) fn legacy_shutdown_signal(&self) -> &ShutdownSignal {
        &self.shutdown
    }
}
