// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! What a redeemed token asks for, and the bounded queue that carries it.

use std::collections::VecDeque;

use crate::WaylandSurfaceId;

use super::{limits::MAX_ACTIVATION_REQUESTS, record::ActivationOrigin};

/// A client asked, with a valid token, for `surface` to be activated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivationRequest {
    pub surface: WaylandSurfaceId,
    pub app_id: Option<String>,
    pub origin: ActivationOrigin,
    /// True when the token followed genuine user input. An untrusted request
    /// should at most mark the window as wanting attention.
    pub trusted: bool,
}

/// Requests waiting for the window policy. When it is full the oldest is
/// dropped: a stale request to focus something is worth less than a new one.
#[derive(Debug, Default)]
pub struct ActivationRequestQueue {
    pending: VecDeque<ActivationRequest>,
}

impl ActivationRequestQueue {
    pub fn push(&mut self, request: ActivationRequest) {
        if self.pending.len() == MAX_ACTIVATION_REQUESTS {
            self.pending.pop_front();
        }
        self.pending.push_back(request);
    }

    pub fn drain(&mut self) -> Vec<ActivationRequest> {
        self.pending.drain(..).collect()
    }

    pub fn len(&self) -> usize {
        self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
}
