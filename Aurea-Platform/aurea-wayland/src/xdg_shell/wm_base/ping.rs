// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-resource ping serial correlation.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};

use wayland_protocols::xdg::shell::server::xdg_wm_base::XdgWmBase;

/// Tracks pings sent through one bound xdg_wm_base resource.
#[derive(Clone, Debug, Default)]
pub(super) struct WmBasePingTracker {
    outstanding: Arc<Mutex<HashSet<u32>>>,
}

impl WmBasePingTracker {
    /// Records a display-allocated serial and sends its ping event.
    pub(super) fn send_ping(&self, resource: &XdgWmBase, serial: u32) -> bool {
        let mut outstanding = match self.outstanding.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        if !outstanding.insert(serial) {
            return false;
        }
        resource.ping(serial);
        true
    }

    /// Consumes a matching pong. Unknown or duplicate serials do not alter state.
    pub(super) fn acknowledge_pong(&self, serial: u32) -> bool {
        let mut outstanding = match self.outstanding.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        outstanding.remove(&serial)
    }

    pub(super) fn has_outstanding_pings(&self) -> bool {
        match self.outstanding.lock() {
            Ok(guard) => !guard.is_empty(),
            Err(poisoned) => !poisoned.into_inner().is_empty(),
        }
    }
}
