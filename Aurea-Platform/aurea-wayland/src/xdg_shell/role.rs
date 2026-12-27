// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! XDG surface role values, separate from generic wl_surface role ownership.

/// The role-specific object assigned to an xdg_surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::xdg_shell) enum XdgSurfaceRole {
    Toplevel,
    Popup,
}
