// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! What can happen to a toplevel.

use crate::{WaylandClientId, WaylandSurfaceId};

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
    Mapped { surface: WaylandSurfaceId },
    /// The client committed a null buffer: the window is hidden but still
    /// exists and may be mapped again.
    Unmapped { surface: WaylandSurfaceId },
    /// The `xdg_toplevel` object is gone, by request or because the client
    /// disconnected.
    Destroyed { surface: WaylandSurfaceId },
}
