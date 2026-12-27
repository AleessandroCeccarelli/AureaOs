// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compositor initialization readiness handshake.

use std::sync::mpsc;
use std::thread::JoinHandle;

use crate::error::ShellError;

/// Waits for successful compositor initialization.
///
/// If the worker exits before reporting readiness, its join result is consumed
/// here so the caller never loses ownership of the worker thread.
pub(super) fn await_compositor_ready(
    ready: mpsc::Receiver<String>,
    compositor_thread: JoinHandle<std::io::Result<()>>,
) -> Result<(String, JoinHandle<std::io::Result<()>>), ShellError> {
    if let Ok(display_name) = ready.recv() {
        if !display_name.is_empty() {
            return Ok((display_name, compositor_thread));
        }
    }

    match compositor_thread.join() {
        Ok(Err(error)) => Err(ShellError::Compositor(error)),
        Ok(Ok(())) => Err(ShellError::InitializationFailed(
            "Compositor stopped before startup",
        )),
        Err(_) => Err(ShellError::CompositorThreadPanicked),
    }
}
