// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard IPC application sessions
// Copyright (C) 2026 Alessandro Ceccarelli

//! One Clipboard client per running application process.
//!
//! The SDK opens a short-lived connection for every request. The Clipboard
//! offer an application publishes must therefore belong to the application
//! process, never to one of its connections: it stays available until the
//! application replaces it, clears it or exits.

use std::{
    collections::HashMap,
    io,
    sync::{Arc, Mutex},
};

use aurea_desktop_api::application::{
    AuthenticatedUnixCallerResolver, PermissionBroker, UnixPeerCredentials,
};

use crate::{AuthorizedApplicationClipboard, ClipboardService};

use super::process_liveness::process_is_alive;

type ProcessKey = (u32, u32, u32, u64);

/// Registry of the authorized Clipboard facade of each live application.
pub(super) struct ApplicationSessions {
    service: Arc<ClipboardService>,
    resolver: Arc<AuthenticatedUnixCallerResolver>,
    permissions: Arc<dyn PermissionBroker>,
    sessions: Mutex<HashMap<ProcessKey, Arc<AuthorizedApplicationClipboard>>>,
}

impl ApplicationSessions {
    pub(super) fn new(
        service: Arc<ClipboardService>,
        resolver: Arc<AuthenticatedUnixCallerResolver>,
        permissions: Arc<dyn PermissionBroker>,
    ) -> Self {
        Self {
            service,
            resolver,
            permissions,
            sessions: Mutex::new(HashMap::new()),
        }
    }

    /// Returns the application's session, authenticating it on first contact.
    pub(super) fn acquire(
        &self,
        peer: UnixPeerCredentials,
    ) -> io::Result<Arc<AuthorizedApplicationClipboard>> {
        let key = (
            peer.process_id,
            peer.user_id,
            peer.group_id,
            peer.process_start_time,
        );
        let mut sessions = self.lock();
        if let Some(existing) = sessions.get(&key) {
            return Ok(Arc::clone(existing));
        }
        let clipboard = AuthorizedApplicationClipboard::register_authenticated_unix_peer(
            Arc::clone(&self.service),
            self.resolver.as_ref(),
            peer,
            Arc::clone(&self.permissions),
        )
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Clipboard peer authorization failed",
            )
        })?;
        let clipboard = Arc::new(clipboard);
        sessions.insert(key, Arc::clone(&clipboard));
        Ok(clipboard)
    }

    /// Releases the sessions of applications that have exited. Dropping a
    /// session unregisters its client and retires the offer it owned.
    pub(super) fn sweep(&self) {
        let exited: Vec<_> = {
            let mut sessions = self.lock();
            let dead: Vec<ProcessKey> = sessions
                .keys()
                .filter(|(pid, _uid, _gid, start)| !process_is_alive(*pid, *start))
                .copied()
                .collect();
            dead.into_iter()
                .filter_map(|key| sessions.remove(&key))
                .collect()
        };
        drop(exited);
    }

    fn lock(
        &self,
    ) -> std::sync::MutexGuard<'_, HashMap<ProcessKey, Arc<AuthorizedApplicationClipboard>>> {
        self.sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
