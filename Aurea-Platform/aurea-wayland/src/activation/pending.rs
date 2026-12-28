// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The half-built token of one `xdg_activation_token_v1` object.

use std::sync::Mutex;

use crate::WaylandSurfaceId;

#[derive(Debug, Default)]
pub struct PendingToken {
    pub serial: Option<u32>,
    pub app_id: Option<String>,
    pub surface: Option<WaylandSurfaceId>,
    pub committed: bool,
}

/// Object data of `xdg_activation_token_v1`.
#[derive(Debug, Default)]
pub struct ActivationTokenObjectData {
    pending: Mutex<PendingToken>,
}

impl ActivationTokenObjectData {
    /// Runs `edit` on the pending token.
    pub fn with<R>(&self, edit: impl FnOnce(&mut PendingToken) -> R) -> R {
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        edit(&mut pending)
    }
}
