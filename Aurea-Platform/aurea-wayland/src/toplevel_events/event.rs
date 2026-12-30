// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! What can happen to a toplevel.

use crate::{WaylandClientId, WaylandSurfaceId};

/// What the client had said about its toplevel when it became visible. The
/// compositor uses it to place the window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToplevelMapInfo {
    pub app_id: Option<String>,
    /// The toplevel it is a dialog of (`xdg_toplevel.set_parent`), when the
    /// parent belongs to the same client.
    pub parent: Option<WaylandSurfaceId>,
    /// The size the client set with `xdg_surface.set_window_geometry`, in
    /// logical pixels. `None` when it set none.
    pub size: Option<(u32, u32)>,
    pub minimum_size: Option<(u32, u32)>,
    pub maximum_size: Option<(u32, u32)>,
}

/// One step in the life of an `xdg_toplevel`, in the order it happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum XdgToplevelEvent {
    /// The client gave `surface` the toplevel role. It is not visible yet.
    Created {
        surface: WaylandSurfaceId,
        client: WaylandClientId,
    },
    /// The first buffer was committed after the initial configure: the
    /// window now has content to show.
    Mapped {
        surface: WaylandSurfaceId,
        info: ToplevelMapInfo,
    },
    /// The client committed a null buffer: the window is hidden but still
    /// exists and may be mapped again.
    Unmapped { surface: WaylandSurfaceId },
    /// The `xdg_toplevel` object is gone, by request or because the client
    /// disconnected.
    Destroyed { surface: WaylandSurfaceId },
}
