// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Client-scoped state shared by one xdg_wm_base and its child surfaces.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use crate::client_access::WaylandClientId;

use super::{children::WmBaseChildTracker, ping::WmBasePingTracker};

/// State attached to one bound xdg_wm_base resource.
#[derive(Clone, Debug)]
pub(super) struct WmBaseObjectData {
    pub(super) client_id: WaylandClientId,
    pub(super) children: WmBaseChildTracker,
    pub(super) pings: WmBasePingTracker,
}

impl WmBaseObjectData {
    pub(super) fn new(client_id: WaylandClientId) -> Self {
        Self {
            client_id,
            children: WmBaseChildTracker::default(),
            pings: WmBasePingTracker::default(),
        }
    }
}
