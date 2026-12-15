// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard IPC runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the listener thread and socket lifecycle for one desktop session.

use std::{
    io,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};

use aurea_desktop_api::application::{AuthenticatedUnixCallerResolver, PermissionBroker};

use crate::ClipboardService;

use super::{ClipboardIpcServer, SystemClipboardIpcHandler};

/// Session-scoped owner for the authenticated Clipboard IPC listener.
///
/// The caller must provide a real installed-application resolver and the
/// session's authoritative permission broker. No identity or consent fallback
/// is created here; construction fails if the socket cannot be secured.
pub struct ClipboardIpcRuntime {
    shutdown: Arc<AtomicBool>,
    server: Option<Arc<ClipboardIpcServer>>,
    worker: Option<JoinHandle<io::Result<()>>>,
}

impl ClipboardIpcRuntime {
    pub fn start(
        socket_path: impl AsRef<Path>,
        service: Arc<ClipboardService>,
        resolver: Arc<AuthenticatedUnixCallerResolver>,
        permissions: Arc<dyn PermissionBroker>,
    ) -> io::Result<Self> {
        let handler = Arc::new(SystemClipboardIpcHandler::new());
        let server = Arc::new(ClipboardIpcServer::bind(
            socket_path,
            service,
            resolver,
            permissions,
            handler,
        )?);
        let shutdown = Arc::new(AtomicBool::new(false));
        let worker_server = Arc::clone(&server);
        let worker_shutdown = Arc::clone(&shutdown);
        let worker = thread::Builder::new()
            .name("aurea-clipboard-ipc-listener".to_owned())
            .spawn(move || worker_server.serve_until(&worker_shutdown))?;

        Ok(Self {
            shutdown,
            server: Some(server),
            worker: Some(worker),
        })
    }

    /// Requests listener shutdown and joins its accept loop.
    ///
    /// Active peer threads use bounded socket timeouts and are allowed to
    /// finish independently. Their connection guards release staged transfers
    /// and application registrations when they exit.
    pub fn shutdown(mut self) -> io::Result<()> {
        self.stop()
    }

    fn stop(&mut self) -> io::Result<()> {
        self.shutdown.store(true, Ordering::Release);
        let result = match self.worker.take() {
            Some(worker) => worker
                .join()
                .map_err(|_| io::Error::other("Clipboard IPC listener thread panicked"))?,
            None => Ok(()),
        };
        // Dropping the server removes only its original socket inode.
        self.server.take();
        result
    }
}

impl Drop for ClipboardIpcRuntime {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ipc_runtime_tests.rs"]
mod tests;
