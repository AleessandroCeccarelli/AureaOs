// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shutdown operations shared by the shell session coordinator.

use std::thread::JoinHandle;

use crate::error::ShellError;
use crate::event::ShellEvent;
use crate::event_bus::EventBus;

/// Requests runtime shutdown through the shell event channel.
pub(super) fn request_shutdown(event_bus: &EventBus) {
    let _ = event_bus.publish(ShellEvent::ShutdownRequested);
}

/// Joins the compositor worker and translates its result into a shell error.
pub(super) fn join_compositor_thread(
    compositor_thread: JoinHandle<std::io::Result<()>>,
) -> Result<(), ShellError> {
    match compositor_thread.join() {
        Ok(result) => result.map_err(ShellError::Compositor),
        Err(_) => Err(ShellError::CompositorThreadPanicked),
    }
}
