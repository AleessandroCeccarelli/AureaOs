// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-resource ping serial allocation and pong correlation.

use std::{
    collections::HashSet,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
};

use wayland_protocols::xdg::shell::server::xdg_wm_base::XdgWmBase;

/// Tracks pings sent through one bound xdg_wm_base resource.
#[derive(Clone, Debug)]
pub(super) struct WmBasePingTracker {
    next_serial: Arc<AtomicU32>,
    outstanding: Arc<Mutex<HashSet<u32>>>,
}

impl Default for WmBasePingTracker {
    fn default() -> Self {
        Self {
            next_serial: Arc::new(AtomicU32::new(1)),
            outstanding: Arc::new(Mutex::new(HashSet::new())),
        }
    }
}

impl WmBasePingTracker {
    /// Allocates a serial not currently outstanding and sends its ping event.
    pub(super) fn send_ping(&self, resource: &XdgWmBase) -> u32 {
        let mut outstanding = match self.outstanding.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        loop {
            let serial = self.next_serial.fetch_add(1, Ordering::Relaxed);
            if outstanding.insert(serial) {
                resource.ping(serial);
                return serial;
            }
        }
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
