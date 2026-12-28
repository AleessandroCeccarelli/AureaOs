// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Publication of the wl_shm global and client-level bookkeeping.

use std::sync::Arc;

use crate::WaylandClientId;

use super::accounting::ShmAccounting;

/// Owns what is shared by every pool: the global's publication state and the
/// per-client budgets.
#[derive(Debug, Default)]
pub struct ShmManager {
    global_created: bool,
    accounting: Arc<ShmAccounting>,
}

impl ShmManager {
    pub fn is_global_created(&self) -> bool {
        self.global_created
    }

    pub fn mark_global_created(&mut self) {
        self.global_created = true;
    }

    pub fn accounting(&self) -> &Arc<ShmAccounting> {
        &self.accounting
    }

    /// After a disconnect. The client's pools and buffers return their
    /// budget as the backend destroys them; this only drops an idle entry.
    pub fn reconcile_client(&self, client: &WaylandClientId) {
        self.accounting.forget_idle(client);
    }
}
