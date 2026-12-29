// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Client-wide accounting for pending damage and retained immutable damage storage.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Weak},
};

use crate::WaylandClientId;

/// Maximum number of pending and physically retained damage rectangles per client.
pub(in crate::core) const MAX_RETAINED_DAMAGE_RECTANGLES_PER_CLIENT: usize = 65_536;

#[derive(Debug, Default)]
pub(in crate::core) struct SurfaceDamageAccounting {
    counts: Mutex<HashMap<WaylandClientId, usize>>,
}

impl SurfaceDamageAccounting {
    pub(in crate::core) fn reserve(
        self: &Arc<Self>,
        client: WaylandClientId,
        rectangles: usize,
    ) -> Option<Arc<SurfaceDamageReservation>> {
        if rectangles == 0 {
            return None;
        }
        {
            let mut counts = self
                .counts
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let count = counts.get(&client).copied().unwrap_or_default();
            if count.saturating_add(rectangles)
                > MAX_RETAINED_DAMAGE_RECTANGLES_PER_CLIENT
            {
                return None;
            }
            counts.insert(client.clone(), count + rectangles);
        }
        Some(Arc::new(SurfaceDamageReservation {
            accounting: Arc::downgrade(self),
            client,
            rectangles,
        }))
    }

    fn release(&self, client: &WaylandClientId, rectangles: usize) {
        let mut counts = self
            .counts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let count = counts.get(client).copied().unwrap_or_default();
        let remaining = count.saturating_sub(rectangles);
        if remaining == 0 {
            counts.remove(client);
        } else {
            counts.insert(client.clone(), remaining);
        }
    }
}

/// Keeps the rectangle budget reserved as long as any snapshot clone retains it.
#[derive(Debug)]
pub(in crate::core) struct SurfaceDamageReservation {
    accounting: Weak<SurfaceDamageAccounting>,
    client: WaylandClientId,
    rectangles: usize,
}

impl Drop for SurfaceDamageReservation {
    fn drop(&mut self) {
        if let Some(accounting) = self.accounting.upgrade() {
            accounting.release(&self.client, self.rectangles);
        }
    }
}
