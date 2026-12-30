// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! xdg_toplevel role subdomain.

mod resource;
mod state;

pub(super) use state::{
    MapSizeSources, SizeConstraintError, XdgToplevelCommitHook, XdgToplevelState,
};

pub(super) use resource::XdgToplevelObjectData;
