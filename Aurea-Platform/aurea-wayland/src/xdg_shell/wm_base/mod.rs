// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! xdg_wm_base resource lifecycle and client-scoped protocol state.

mod children;
mod dispatch;
mod ping;
mod state;

use wayland_protocols::xdg::shell::server::xdg_wm_base::XdgWmBase;

pub(super) use children::WmBaseChildLease;
pub(super) use state::WmBaseObjectData;

impl WmBaseObjectData {
    /// Starts a ping on this exact client-bound wm_base resource.
    pub(super) fn send_ping(&self, resource: &XdgWmBase) -> u32 {
        self.pings.send_ping(resource)
    }

    /// Acquires the lifetime token owned by one child xdg_surface resource.
    pub(super) fn register_surface_child(&self) -> WmBaseChildLease {
        self.children.register_surface()
    }
}
