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

/// The `xdg_wm_base` version advertised to clients. Toplevels are served;
/// popups are refused with a protocol error until they are implemented.
pub(crate) const AUREA_XDG_WM_BASE_VERSION: u32 = 5;

pub(in crate::xdg_shell) use children::WmBaseChildLease;
pub(super) use state::WmBaseObjectData;

impl WmBaseObjectData {
    /// Starts a ping using the display-wide serial allocator.
    pub(super) fn send_ping(&self, resource: &XdgWmBase, serial: u32) -> bool {
        self.pings.send_ping(resource, serial)
    }

    /// Acquires the lifetime token owned by one child xdg_surface resource.
    pub(super) fn register_surface_child(&self) -> WmBaseChildLease {
        self.children.register_surface()
    }
}
