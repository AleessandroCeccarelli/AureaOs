// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Manager that starts and owns the Clipboard IPC listener.

use std::sync::Arc;

use aurea_clipboard::{ClipboardService, ipc::ClipboardIpcRuntime};
use aurea_desktop_api::application::PermissionConsent;

use super::{identity, permissions, runtime_directory, stale_socket};

const SOCKET_NAME: &str = "clipboard.sock";

/// Keeps the listener alive for the lifetime of the desktop session.
pub struct ClipboardIpcSession {
    _runtime: ClipboardIpcRuntime,
}

impl ClipboardIpcSession {
    /// Starts the endpoint at `$XDG_RUNTIME_DIR/aureaos/clipboard.sock`.
    pub fn start(
        service: Arc<ClipboardService>,
        consent: Arc<dyn PermissionConsent>,
    ) -> Result<Self, String> {
        let directory = runtime_directory::ensure().map_err(|error| error.to_string())?;
        let socket = directory.join(SOCKET_NAME);
        stale_socket::remove_if_stale(&socket).map_err(|error| error.to_string())?;
        let resolver = identity::caller_resolver()?;
        let broker = permissions::broker(consent)?;
        let runtime = ClipboardIpcRuntime::start(&socket, service, resolver, broker)
            .map_err(|error| format!("cannot listen on {}: {error}", socket.display()))?;
        Ok(Self { _runtime: runtime })
    }
}
