// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dedicated compositor worker: owner-thread entry and shutdown reporting.

use std::{
    io,
    panic::{self, AssertUnwindSafe},
    sync::{atomic::Ordering, mpsc},
};

use crate::event_bus::EventBus;

use super::{
    shutdown,
    worker_context::CompositorWorkerContext,
    worker_protocol::{WorkerEndpoint, WorkerReport},
};

/// Runs one compositor entry point on the already-created owner thread.
///
/// The entry point is responsible for constructing its concrete runtime on
/// this thread, publishing readiness after setup, waiting for Shell's start
/// gate, and dispatching until shutdown. A successful return is accepted only
/// after the entry explicitly reports verified teardown completion.
pub(super) fn run(
    entry: impl FnOnce(CompositorWorkerContext) -> io::Result<()> + Send + 'static,
    shutdown_signal: aurea_desktop_api::ShutdownSignal,
    event_bus: EventBus,
    ready_sender: mpsc::SyncSender<String>,
    start_receiver: mpsc::Receiver<()>,
    protocol: WorkerEndpoint,
) -> io::Result<()> {
    let reports = protocol.reports.clone();
    let completion_reported = protocol.completion_reported.clone();
    let context =
        CompositorWorkerContext::new(shutdown_signal, ready_sender, start_receiver, protocol);

    let result = panic::catch_unwind(AssertUnwindSafe(|| entry(context)));

    let worker_result = match result {
        Ok(Ok(())) => {
            if completion_reported.load(Ordering::Acquire) {
                match reports.send(WorkerReport::TeardownComplete) {
                    Ok(()) => Ok(()),
                    Err(_) => Err(io::Error::other(
                        "Shell recovery coordinator disconnected",
                    )),
                }
            } else {
                let diagnostic =
                    "worker entry returned without verified teardown completion";
                let _ = reports.send(WorkerReport::failed(None, diagnostic));
                Err(io::Error::other(diagnostic))
            }
        }
        Ok(Err(error)) => {
            let _ = reports.send(WorkerReport::failed(None, error.to_string()));
            Err(error)
        }
        Err(payload) => {
            let diagnostic = panic_diagnostic(payload.as_ref());
            let _ = reports.send(WorkerReport::failed(None, diagnostic));
            panic::resume_unwind(payload);
        }
    };

    // This event only wakes/quiesces the ordinary Shell loop. It is not a
    // terminal-success signal; only WorkerReport::TeardownComplete can prove
    // that the worker released its owned resources.
    shutdown::request_shutdown(&event_bus);

    worker_result
}

fn panic_diagnostic(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_owned()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "compositor worker panicked with a non-string payload".to_owned()
    }
}
