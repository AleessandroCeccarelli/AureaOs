// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! One client-owned wl_callback resource awaiting frame completion.

use wayland_server::protocol::wl_callback::WlCallback;

use crate::WaylandClientId;

/// A callback registration retains the exact protocol resource and its owner.
#[derive(Clone, Debug)]
pub(in crate::core) struct FrameCallbackRegistration {
    resource: WlCallback,
    client: WaylandClientId,
}

impl FrameCallbackRegistration {
    pub(in crate::core) fn new(resource: WlCallback, client: WaylandClientId) -> Self {
        Self { resource, client }
    }

    pub(in crate::core) fn resource(&self) -> &WlCallback {
        &self.resource
    }

    pub(in crate::core) fn client(&self) -> &WaylandClientId {
        &self.client
    }
}
