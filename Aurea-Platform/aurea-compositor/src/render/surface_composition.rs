// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Surface-composition manager delegating to focused rendering modules.

use crate::render::RenderScene;

use crate::render::surface_tree::SurfaceTreeSnapshot;
use smithay::{
    desktop::PopupManager,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Physical, Point},
    wayland::shell::xdg::ToplevelSurface,
};

mod elements;
mod hit_testing;
mod previews;
mod snapshots;
