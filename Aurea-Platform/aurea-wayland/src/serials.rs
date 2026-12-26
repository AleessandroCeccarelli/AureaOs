// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Display-wide allocation of protocol event serials.

use std::sync::atomic::{AtomicU32, Ordering};

/// Allocates serials from one display-wide sequence shared by protocol domains.
#[derive(Debug)]
pub struct ServerSerialAllocator {
    next: AtomicU32,
}

impl Default for ServerSerialAllocator {
    fn default() -> Self {
        Self {
            next: AtomicU32::new(1),
        }
    }
}

impl ServerSerialAllocator {
    /// Returns the next serial in the display-wide sequence.
    ///
    /// Serial values are opaque protocol tokens. Wrapping follows the
    /// unsigned 32-bit serial space defined by Wayland.
    pub fn next(&self) -> u32 {
        self.next.fetch_add(1, Ordering::Relaxed)
    }
}
