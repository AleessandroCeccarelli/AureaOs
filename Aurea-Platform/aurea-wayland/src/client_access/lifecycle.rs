// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Delivery queue for Wayland client disconnect lifecycle notifications.

use std::sync::{Arc, Mutex};

use wayland_server::backend::ClientId;

use super::identity::WaylandClientId;

/// Shared queue populated by backend disconnect callbacks and drained by the
/// compositor owner thread.
#[derive(Clone, Debug, Default)]
pub(super) struct ClientDisconnectQueue {
    pending: Arc<Mutex<Vec<WaylandClientId>>>,
}

impl ClientDisconnectQueue {
    pub(super) fn record(&self, client_id: ClientId) {
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        pending.push(WaylandClientId::from_backend(client_id));
    }

    pub(super) fn drain(&self) -> Vec<WaylandClientId> {
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        std::mem::take(&mut *pending)
    }
}
