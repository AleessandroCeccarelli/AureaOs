// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable callback batch associated with one committed surface generation.

use std::sync::Arc;

use crate::core::surface::WaylandSurfaceId;

use super::FrameCallbackRegistration;

/// Callback registrations captured by one exact surface commit.
#[derive(Clone, Debug)]
pub(in crate::core) struct FrameCallbackBatch {
    surface: WaylandSurfaceId,
    generation: u64,
    registrations: Arc<[FrameCallbackRegistration]>,
}

impl FrameCallbackBatch {
    pub(in crate::core) fn new(
        surface: WaylandSurfaceId,
        generation: u64,
        registrations: Vec<FrameCallbackRegistration>,
    ) -> Self {
        Self {
            surface,
            generation,
            registrations: Arc::from(registrations),
        }
    }

    pub(in crate::core) fn surface(&self) -> &WaylandSurfaceId {
        &self.surface
    }

    pub(in crate::core) fn generation(&self) -> u64 {
        self.generation
    }

    pub(in crate::core) fn registrations(&self) -> &[FrameCallbackRegistration] {
        &self.registrations
    }
}
