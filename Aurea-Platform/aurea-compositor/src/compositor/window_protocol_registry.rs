// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland resource mapping for protocol-independent AureaOS window identities.
//!
//! This adapter is deliberately separate from `aurea-windowing`: protocol
//! resources live here, while geometry, focus and workspace policy live in
//! the native windowing service.

use std::collections::BTreeMap;

use aurea_windowing::WindowId;
use wayland_server::protocol::wl_surface::WlSurface;

#[derive(Default)]
pub(super) struct WindowProtocolRegistry {
    surfaces: BTreeMap<WindowId, WlSurface>,
}

impl WindowProtocolRegistry {
    pub(super) fn bind(&mut self, id: WindowId, surface: WlSurface) -> bool {
        if self.surfaces.contains_key(&id) {
            return false;
        }
        self.surfaces.insert(id, surface);
        true
    }

    pub(super) fn unbind(&mut self, id: WindowId) -> Option<WlSurface> {
        self.surfaces.remove(&id)
    }

    pub(super) fn id_for_surface(&self, surface: &WlSurface) -> Option<WindowId> {
        self.surfaces.iter()
            .find_map(|(id, candidate)| (candidate == surface).then_some(*id))
    }

    pub(super) fn surface(&self, id: WindowId) -> Option<&WlSurface> {
        self.surfaces.get(&id)
    }

    pub(super) fn len(&self) -> usize {
        self.surfaces.len()
    }
}
