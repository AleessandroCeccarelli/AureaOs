// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Lifetime accounting for xdg_surface children of one wm_base resource.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

/// Shared count of live xdg_surface resources created through one wm_base.
#[derive(Clone, Debug, Default)]
pub(super) struct WmBaseChildTracker {
    live_surfaces: Arc<AtomicUsize>,
}

impl WmBaseChildTracker {
    /// Registers one live xdg_surface and returns its unique lifetime lease.
    pub(super) fn register_surface(&self) -> WmBaseChildLease {
        self.live_surfaces.fetch_add(1, Ordering::AcqRel);
        WmBaseChildLease {
            live_surfaces: Arc::clone(&self.live_surfaces),
        }
    }

    pub(super) fn has_live_surfaces(&self) -> bool {
        self.live_surfaces.load(Ordering::Acquire) != 0
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn live_surface_count(&self) -> usize {
        self.live_surfaces.load(Ordering::Acquire)
    }
}

/// Non-cloneable ownership token; dropping the xdg_surface data releases it.
#[derive(Debug)]
pub(super) struct WmBaseChildLease {
    live_surfaces: Arc<AtomicUsize>,
}

impl Drop for WmBaseChildLease {
    fn drop(&mut self) {
        let _ = self.live_surfaces.fetch_update(
            Ordering::AcqRel,
            Ordering::Acquire,
            |count| count.checked_sub(1),
        );
    }
}
