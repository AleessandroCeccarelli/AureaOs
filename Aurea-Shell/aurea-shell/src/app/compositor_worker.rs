// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dedicated compositor worker: owner-thread entry and shutdown reporting.

use std::{
    io,
    panic::{self, AssertUnwindSafe},
    sync::mpsc,
};

use crate::event_bus::EventBus;

use super::{
    shutdown,
    worker_context::CompositorWorkerContext,
    worker_protocol::WorkerEndpoint,
};

/// Runs one compositor entry point on the already-created owner thread.
///
/// The entry point is responsible for constructing its concrete runtime on
/// this thread, publishing readiness after setup, waiting for Shell's start
/// gate, and dispatching until shutdown. The worker wrapper guarantees that
/// every normal return or panic publishes Shell shutdown.
pub(super) fn run(
    entry: impl FnOnce(CompositorWorkerContext) -> io::Result<()> + Send + 'static,
    shutdown_signal: aurea_desktop_api::ShutdownSignal,
    event_bus: EventBus,
    ready_sender: mpsc::SyncSender<String>,
    start_receiver: mpsc::Receiver<()>,
    protocol: WorkerEndpoint,
) -> io::Result<()> {
    let context =
        CompositorWorkerContext::new(shutdown_signal, ready_sender, start_receiver, protocol);

    let result = panic::catch_unwind(AssertUnwindSafe(|| entry(context)));

    // Every compositor termination, including startup cancellation and panic,
    // must release the Shell event loop.
    shutdown::request_shutdown(&event_bus);

    match result {
        Ok(result) => result,
        Err(payload) => panic::resume_unwind(payload),
    }
}
