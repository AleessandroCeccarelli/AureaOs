// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded per-surface staging of frame callback registrations.

use super::{FrameCallbackBatch, FrameCallbackRegistration};
use crate::core::surface::WaylandSurfaceId;

/// Prevents one client from growing a surface's uncommitted callback queue
/// without bound. The protocol dispatcher must turn exhaustion into a
/// protocol resource error; it must not silently discard a registration.
pub(in crate::core) const MAX_PENDING_FRAME_CALLBACKS: usize = 256;

/// Owns callback requests received since the last applicable surface commit.
#[derive(Clone, Debug, Default)]
pub(in crate::core) struct FrameCallbackManager {
    pending: Vec<FrameCallbackRegistration>,
}

impl FrameCallbackManager {
    pub(in crate::core) fn stage(
        &mut self,
        registration: FrameCallbackRegistration,
    ) -> Result<(), FrameCallbackRegistration> {
        if self.pending.len() >= MAX_PENDING_FRAME_CALLBACKS {
            return Err(registration);
        }
        self.pending.push(registration);
        Ok(())
    }

    /// Captures the current queue for the exact generation created by commit.
    pub(in crate::core) fn take_batch(
        &mut self,
        surface: WaylandSurfaceId,
        generation: u64,
    ) -> Option<FrameCallbackBatch> {
        if self.pending.is_empty() {
            return None;
        }
        Some(FrameCallbackBatch::new(
            surface,
            generation,
            std::mem::take(&mut self.pending),
        ))
    }

    pub(in crate::core) fn pending_len(&self) -> usize {
        self.pending.len()
    }

    pub(in crate::core) fn remove_client(&mut self, client: &crate::WaylandClientId) -> usize {
        let before = self.pending.len();
        self.pending
            .retain(|registration| registration.client() != client);
        before - self.pending.len()
    }
}
