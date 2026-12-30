// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! One immutable drag icon frame plus its renderer-use lease.

use aurea_wayland::{BufferUseLease, DragIconSnapshot};

/// A drag icon snapshot whose buffer is leased for renderer access.
///
/// The caller must pass this frame to `DragOverlayManager::complete` after
/// compositing. The lease is intentionally single-owner and cannot be cloned.
#[derive(Debug)]
pub struct DragOverlayFrame {
    visual: DragIconSnapshot,
    lease: BufferUseLease,
}

impl DragOverlayFrame {
    pub(crate) fn new(visual: DragIconSnapshot, lease: BufferUseLease) -> Self {
        Self { visual, lease }
    }

    pub fn visual(&self) -> &DragIconSnapshot {
        &self.visual
    }

    pub(crate) fn into_lease(self) -> BufferUseLease {
        self.lease
    }
}
