// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Client-wide accounting for frame callbacks across pending and committed stages.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Weak},
};

use crate::WaylandClientId;

/// Maximum number of live callback registrations retained by one client.
pub(in crate::core) const MAX_OUTSTANDING_FRAME_CALLBACKS_PER_CLIENT: usize = 4096;

/// Shared callback budget. A registration keeps its reservation through every
/// pending, synchronized, submitted and completion-owned stage.
#[derive(Debug, Default)]
pub(in crate::core) struct FrameCallbackAccounting {
    counts: Mutex<HashMap<WaylandClientId, usize>>,
}

impl FrameCallbackAccounting {
    pub(in crate::core) fn reserve(
        self: &Arc<Self>,
        client: WaylandClientId,
    ) -> Option<Arc<FrameCallbackReservation>> {
        {
            let mut counts = self
                .counts
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let count = counts.get(&client).copied().unwrap_or_default();
            if count >= MAX_OUTSTANDING_FRAME_CALLBACKS_PER_CLIENT {
                return None;
            }
            counts.insert(client.clone(), count + 1);
        }

        Some(Arc::new(FrameCallbackReservation {
            accounting: Arc::downgrade(self),
            client,
        }))
    }

    fn release(&self, client: &WaylandClientId) {
        let mut counts = self
            .counts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let count = counts.get(client).copied().unwrap_or_default();
        if count <= 1 {
            counts.remove(client);
        } else {
            counts.insert(client.clone(), count - 1);
        }
    }
}

/// RAII lease retained by the callback registration until its final owner drops.
#[derive(Debug)]
pub(in crate::core) struct FrameCallbackReservation {
    accounting: Weak<FrameCallbackAccounting>,
    client: WaylandClientId,
}

impl Drop for FrameCallbackReservation {
    fn drop(&mut self) {
        if let Some(accounting) = self.accounting.upgrade() {
            accounting.release(&self.client);
        }
    }
}
