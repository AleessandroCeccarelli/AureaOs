// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dedicated compositor worker: creation, capability handoff and dispatch.

use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc;
use aurea_desktop_api::{CompositorCreateInfo, CompositorFactory, ShutdownSignal};

use crate::event_bus::EventBus;

use super::shutdown;

/// Owns the compositor thread's complete initialization and dispatch sequence.
pub(super) fn run(
    factory: impl CompositorFactory,
    info: CompositorCreateInfo,
    shutdown_signal: ShutdownSignal,
    event_bus: EventBus,
    ready_sender: mpsc::SyncSender<()>,
    trusted_input_method_sender: mpsc::SyncSender<
        Option<aurea_desktop_api::TrustedInputMethodConnection>,
    >,
    start_receiver: mpsc::Receiver<()>,
) -> std::io::Result<()> {
    // The compositor is created on the thread that will own and dispatch it.
    let mut compositor = factory.create(info)?;

    // Transfer the private capability before advertising readiness.
    let trusted_connection = compositor.take_trusted_input_method_connection();
    trusted_input_method_sender
        .send(trusted_connection)
        .map_err(|_| std::io::Error::other("Shell input-method receiver was dropped"))?;

    // Readiness means construction and capability transfer both succeeded.
    ready_sender
        .send(())
        .map_err(|_| std::io::Error::other("Shell startup was cancelled"))?;

    // Keep the compositor idle until the shell runtime and signal handler are ready.
    if start_receiver.recv().is_err() {
        return Ok(());
    }

    // Convert a compositor panic into a shell shutdown event before propagating it.
    let result = panic::catch_unwind(AssertUnwindSafe(|| compositor.run(&shutdown_signal)));

    // Every compositor termination must release the shell event loop.
    shutdown::request_shutdown(&event_bus);

    match result {
        Ok(result) => result,
        Err(payload) => panic::resume_unwind(payload),
    }
}
